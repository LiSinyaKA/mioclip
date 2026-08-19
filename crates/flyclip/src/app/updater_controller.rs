//! Software update check, downloading, installation, and release URL opening.

use super::AppFrame;

impl AppFrame {
    pub fn check_update(&mut self, cx: &mut gpui::Context<AppFrame>) {
        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, _window, cx| {
                view.update_checking = true;
                cx.notify();
            });
        }

        let (tx, rx) =
            async_channel::unbounded::<Result<Option<crate::updater::UpdateInfo>, String>>();
        let current_version = env!("CARGO_PKG_VERSION");

        std::thread::spawn(move || {
            let res = crate::updater::check_update(current_version).map_err(|e| e.to_string());
            let _ = tx.send_blocking(res);
        });

        let current_version_str = current_version.to_string();
        cx.spawn(async move |weak, cx| {
            if let Ok(res) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        if let Some(handle) = frame.settings_window.as_ref() {
                            let _ = handle.update(cx, |view, _window, cx| {
                                view.update_checking = false;
                                match res {
                                    Ok(Some(info)) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::UpdateAvailable {
                                                current_version: info.current_version,
                                                latest_version: info.latest_version,
                                                release_notes: info.release_notes,
                                                html_url: info.html_url,
                                                installer_url: info.installer_url,
                                                portable_url: info.portable_url,
                                                is_portable: crate::settings::is_portable(),
                                            });
                                    }
                                    Ok(None) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::UpToDate {
                                                version: current_version_str.clone(),
                                            });
                                    }
                                    Err(err) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::Error(err));
                                    }
                                }
                                cx.notify();
                            });
                        }
                    });
                });
            }
        })
        .detach();
    }

    pub fn download_update(
        &mut self,
        url: String,
        latest_version: String,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let dest =
            crate::updater::update_download_dest(&format!("flyclip-v{latest_version}-setup.exe"));

        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, _window, cx| {
                view.update_dialog = Some(flyclip_ui::UpdateDialogState::Downloading {
                    latest_version: latest_version.clone(),
                    percent: Some(0.0),
                    status: "正在建立连接...".to_string(),
                });
                cx.notify();
            });
        }

        let (tx, rx) =
            async_channel::unbounded::<Result<crate::downloader::DownloadProgress, String>>();
        let dest_clone = dest.clone();
        let latest_ver = latest_version.clone();

        std::thread::spawn(move || {
            let tx_prog = tx.clone();
            let res = crate::downloader::download_file_streaming(&url, &dest_clone, move |p| {
                let _ = tx_prog.send_blocking(Ok(p));
            });
            if let Err(e) = res {
                let _ = tx.send_blocking(Err(e.to_string()));
            }
        });

        cx.spawn(async move |weak, cx| {
            while let Ok(msg) = rx.recv().await {
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        if let Some(handle) = frame.settings_window.as_ref() {
                            let _ = handle.update(cx, |view, _window, cx| {
                                match msg {
                                    Ok(prog) => {
                                        if prog.percent == Some(1.0) {
                                            view.update_dialog = Some(
                                                flyclip_ui::UpdateDialogState::ReadyToInstall {
                                                    installer_path: dest.display().to_string(),
                                                },
                                            );
                                        } else {
                                            view.update_dialog =
                                                Some(flyclip_ui::UpdateDialogState::Downloading {
                                                    latest_version: latest_ver.clone(),
                                                    percent: prog.percent,
                                                    status: prog.status,
                                                });
                                        }
                                    }
                                    Err(err) => {
                                        view.update_dialog =
                                            Some(flyclip_ui::UpdateDialogState::Error(err));
                                    }
                                }
                                cx.notify();
                            });
                        }
                    });
                });
            }
        })
        .detach();
    }

    pub fn install_update(&mut self, installer_path: String, cx: &mut gpui::Context<AppFrame>) {
        let path = std::path::PathBuf::from(installer_path);
        if let Err(e) = crate::updater::launch_installer(&path) {
            tracing::error!("failed to launch installer: {e}");
            if let Some(handle) = self.settings_window.as_ref() {
                let _ = handle.update(cx, |view, _window, cx| {
                    view.update_dialog = Some(flyclip_ui::UpdateDialogState::Error(e.to_string()));
                    cx.notify();
                });
            }
        } else {
            // Exit cleanly so setup can replace executable files smoothly
            cx.quit();
        }
    }

    pub fn open_release_url(&mut self, url: String, _cx: &mut gpui::Context<AppFrame>) {
        let _ = flyclip_exec::open_url(&url);
    }
}
