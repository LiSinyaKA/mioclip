//! Settings window management, lifecycle, callbacks, and configuration persistence.

use std::sync::Arc;

use flyclip_ext::registry::ExtensionEntry;
use flyclip_ui::SettingsView;
use flyclip_ui::settings_view::SettingsCallbacks;
use gpui::{App, AppContext, TitlebarOptions, WindowBounds, WindowKind, WindowOptions};

use crate::settings;

use super::extensions_loader::{
    describe_row, flatten_options, load_all, option_fields, remove_path_recursive,
};
use super::types::{SEPARATOR_ID_PREFIX, entry_id, is_builtin, is_separator, reenter};
use super::{AppFrame, register_hotkey};

impl AppFrame {
    pub fn show_main(&mut self, cx: &mut gpui::Context<AppFrame>) {
        // Checked on the way in rather than watched continuously: it can only
        // become true while capturing, and this is the moment the user is
        // actually looking at the setting it explains.
        let stood_down = flyclip_core::capture::clipboard::stood_down();

        // Already open: refresh and raise it. A window hidden behind others is
        // the common case when a second instance is started.
        if let Some(handle) = self.settings_window.as_ref() {
            let _ = handle.update(cx, |view, window, cx| {
                view.clipboard_stood_down = stood_down;
                self.publish(view, cx);
                window.activate_window();
            });
            return;
        }

        // Every callback re-enters through the frame's entity, so the window
        // can be rebuilt at any time without the wiring changing.
        let weak = cx.entity().downgrade();
        let view = cx.new(|cx| {
            SettingsView::new(
                env!("CARGO_PKG_VERSION"),
                SettingsCallbacks {
                    toggle_auto: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_auto_trigger(!frame.settings.auto_trigger, cx)
                    })),
                    toggle_fallback: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_clipboard_fallback(!frame.settings.clipboard_fallback, cx)
                    })),
                    toggle_hold: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_hold_trigger(!frame.settings.hold_trigger, cx)
                    })),
                    toggle_autostart: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.set_start_with_windows(!frame.settings.start_with_windows, cx)
                    })),
                    open_extensions: Box::new(reenter(weak.clone(), |frame, _| {
                        frame.open_extensions_dir()
                    })),
                    toggle_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.toggle_extension(index, cx));
                        }
                    }),
                    reorder_extension: Box::new({
                        let weak = weak.clone();
                        move |from, to, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.reorder_extension(from, to, cx));
                        }
                    }),
                    set_option: Box::new({
                        let weak = weak.clone();
                        move |index, option, value, cx: &mut App| {
                            let _ = weak
                                .update(cx, |frame, cx| frame.set_option(index, option, value, cx));
                        }
                    }),
                    set_extension_icon: Box::new({
                        let weak = weak.clone();
                        move |index, icon, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.set_extension_icon(index, icon, cx);
                            });
                        }
                    }),
                    confirm_install: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.confirm_install(cx)
                    })),
                    cancel_install: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.cancel_install(cx)
                    })),
                    delete_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.delete_extension(index, cx));
                        }
                    }),
                    update_extension: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.update_extension(index, cx));
                        }
                    }),
                    add_separator: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.add_separator(cx)
                    })),
                    set_theme: Box::new({
                        let weak = weak.clone();
                        move |mode, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_theme(mode, cx));
                        }
                    }),
                    set_language: Box::new({
                        let weak = weak.clone();
                        move |lang, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_language(lang, cx));
                        }
                    }),
                    set_bar_offset: Box::new({
                        let weak = weak.clone();
                        move |offset, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_bar_offset(offset, cx));
                        }
                    }),
                    add_excluded_app: Box::new({
                        let weak = weak.clone();
                        move |app, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.add_excluded_app(app, cx));
                        }
                    }),
                    remove_excluded_app: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.remove_excluded_app(index, cx));
                        }
                    }),
                    set_app_rule_mode: Box::new({
                        let weak = weak.clone();
                        move |index, mode, cx: &mut App| {
                            let _ = weak
                                .update(cx, |frame, cx| frame.set_app_rule_mode(index, mode, cx));
                        }
                    }),
                    add_excluded_url: Box::new({
                        let weak = weak.clone();
                        move |url, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.add_excluded_url(url, cx));
                        }
                    }),
                    remove_excluded_url: Box::new({
                        let weak = weak.clone();
                        move |index, cx: &mut App| {
                            let _ =
                                weak.update(cx, |frame, cx| frame.remove_excluded_url(index, cx));
                        }
                    }),
                    browse_exe_app: Box::new({
                        let weak = weak.clone();
                        move |cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.browse_exe_app(cx));
                        }
                    }),
                    set_hotkey: Box::new({
                        let weak = weak.clone();
                        move |spec, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| frame.set_hotkey(spec, cx));
                        }
                    }),
                    check_update: Box::new(reenter(weak.clone(), |frame, cx| {
                        frame.check_update(cx);
                    })),
                    download_update: Box::new({
                        let weak = weak.clone();
                        move |url, ver, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.download_update(url, ver, cx);
                            });
                        }
                    }),
                    install_update: Box::new({
                        let weak = weak.clone();
                        move |path, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.install_update(path, cx);
                            });
                        }
                    }),
                    open_release_url: Box::new({
                        let weak = weak.clone();
                        move |url, cx: &mut App| {
                            let _ = weak.update(cx, |frame, cx| {
                                frame.open_release_url(url, cx);
                            });
                        }
                    }),
                    drop_extension: Box::new(|paths, _cx: &mut App| {
                        crate::protocol::handle_paths(paths);
                    }),
                },
                flyclip_core::system_is_dark(),
                flyclip_core::system_is_chinese(),
                cx,
            )
        });
        view.update(cx, |view, cx| self.publish(view, cx));

        let bounds = gpui::Bounds::centered(None, gpui::size(gpui::px(920.0), gpui::px(640.0)), cx);
        let handle = match cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("flyclip".into()),
                    ..Default::default()
                }),
                focus: true,
                show: true,
                kind: WindowKind::Normal,
                ..Default::default()
            },
            |_, _| view.clone(),
        ) {
            Ok(handle) => handle,
            Err(e) => {
                tracing::error!("could not open the settings window: {e}");
                return;
            }
        };

        self.settings_id = Some(handle.window_id());
        self.settings_window = Some(handle);
    }

    pub fn show_install_dialog(
        &mut self,
        req: crate::protocol::InstallRequest,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        self.pending_install = Some(req.clone());
        self.show_main(cx);

        let i18n = flyclip_ui::I18n::new(
            flyclip_ui::Language::from_u8(self.settings.language),
            flyclip_core::system_is_chinese(),
        );

        let is_snippet = req.data.is_some();
        let source_desc = if req.url.is_some() {
            i18n.install_source_online()
        } else if let Some(ref file_path) = req.file_path {
            let fname = file_path
                .file_name()
                .and_then(|f| f.to_str())
                .unwrap_or("package");
            i18n.install_source_local(fname)
        } else {
            i18n.install_source_snippet()
        };

        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, window, cx| {
                        view.set_install_dialog(
                            Some(flyclip_ui::InstallDialog {
                                name: req.name.clone(),
                                id: req.id.clone(),
                                source: source_desc,
                                is_snippet,
                                is_installing: false,
                                progress: None,
                                progress_label: String::new(),
                            }),
                            cx,
                        );
                        window.activate_window();
                    });
                }
            });
        });
    }

    pub fn confirm_install(&mut self, cx: &mut gpui::Context<AppFrame>) {
        let Some(req) = self.pending_install.clone() else {
            return;
        };

        let Some(ext_dir) = settings::extensions_dir() else {
            tracing::warn!("extensions directory not available");
            return;
        };
        let _ = std::fs::create_dir_all(&ext_dir);

        let ext_name = req.name.clone();
        let ext_id = req.id.clone().unwrap_or_else(|| req.name.clone());

        if let Some(url) = req.url {
            let filename = format!("{}.flyclipextz", req.name);
            let dest = ext_dir.join(&filename);
            let url_clone = url.clone();
            let dest_clone = dest.clone();

            enum DownloadMsg {
                Progress(crate::downloader::DownloadProgress),
                Finished(Result<(), String>),
            }

            let (tx, rx) = async_channel::unbounded::<DownloadMsg>();

            // Spawn native Rust streaming download thread
            std::thread::spawn({
                let tx = tx.clone();
                move || {
                    let tx_progress = tx.clone();
                    let res = crate::downloader::download_file_streaming(
                        &url_clone,
                        &dest_clone,
                        move |p| {
                            let _ = tx_progress.send_blocking(DownloadMsg::Progress(p));
                        },
                    );
                    let finished_res = res.map_err(|e| e.to_string());
                    let _ = tx.send_blocking(DownloadMsg::Finished(finished_res));
                }
            });

            // Listen to progress on UI thread
            cx.spawn(async move |weak, cx| {
                let mut download_result: Result<(), String> = Err("download incomplete".into());
                while let Ok(msg) = rx.recv().await {
                    match msg {
                        DownloadMsg::Progress(progress) => {
                            let _ = cx.update(|cx| {
                                let _ = weak.update(cx, |frame, cx| {
                                    if let Some(handle) = frame.settings_window.as_ref() {
                                        let _ = handle.update(cx, |view, _, cx| {
                                            if let Some(d) = view.install_dialog.as_mut() {
                                                d.is_installing = true;
                                                d.progress = progress.percent;
                                                d.progress_label = progress.status.clone();
                                                cx.notify();
                                            }
                                        });
                                    }
                                });
                            });
                        }
                        DownloadMsg::Finished(res) => {
                            download_result = res;
                        }
                    }
                }

                // Download finished, complete installation
                let _ = cx.update(|cx| {
                    let _ = weak.update(cx, |frame, cx| {
                        frame.pending_install = None;
                        let success = download_result.is_ok();
                        if success {
                            frame.settings.extension_order.retain(|id| id != &ext_id);
                            frame.settings.extension_order.insert(0, ext_id.clone());
                            frame
                                .settings
                                .extension_sources
                                .insert(ext_id.clone(), url.clone());
                            frame.persist();
                        } else if let Err(ref e) = download_result {
                            tracing::error!("download failed for extension {ext_name}: {e}");
                        }

                        // Reload all extensions into runtime and UI
                        let (extensions, actions) = load_all(&frame.settings);
                        let options =
                            flatten_options(&extensions, &frame.settings.extension_options);
                        frame.extensions = extensions;
                        frame.actions = Arc::new(actions);
                        frame.options = Arc::new(options);
                        frame.reload_actions();

                        if let Some(handle) = frame.settings_window.as_ref() {
                            let i18n = flyclip_ui::I18n::new(
                                flyclip_ui::Language::from_u8(frame.settings.language),
                                flyclip_core::system_is_chinese(),
                            );
                            let banner = if success {
                                flyclip_ui::Banner {
                                    message: i18n.banner_installed(&ext_name),
                                    is_error: false,
                                }
                            } else {
                                flyclip_ui::Banner {
                                    message: i18n.banner_install_network_failed(&ext_name),
                                    is_error: true,
                                }
                            };

                            let _ = handle.update(cx, |view, window, cx| {
                                view.set_install_dialog(None, cx);
                                view.set_banner(Some(banner), cx);
                                view.set_page(flyclip_ui::Page::Extensions, cx);
                                frame.publish(view, cx);
                                window.activate_window();
                            });
                        }
                    });
                });
            })
            .detach();
        } else if let Some(content) = req.data {
            self.pending_install = None;
            let folder = ext_dir.join(format!("{}.flyclipext", req.name));
            let _ = std::fs::create_dir_all(&folder);
            let config_file = folder.join("Config.yaml");
            let install_success = if let Err(e) = std::fs::write(&config_file, content) {
                tracing::error!("could not write snippet to {}: {e}", config_file.display());
                false
            } else {
                tracing::info!(
                    "extension snippet installed successfully at {}",
                    config_file.display()
                );
                let ext_id = req.id.clone().unwrap_or_else(|| req.name.clone());
                self.settings.extension_order.retain(|id| id != &ext_id);
                self.settings.extension_order.insert(0, ext_id);
                self.persist();
                true
            };

            // Reload all extensions into runtime and UI
            let (extensions, actions) = load_all(&self.settings);
            let options = flatten_options(&extensions, &self.settings.extension_options);
            self.extensions = extensions;
            self.actions = Arc::new(actions);
            self.options = Arc::new(options);
            self.reload_actions();

            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |frame, cx| {
                    if let Some(handle) = frame.settings_window.as_ref() {
                        let i18n = flyclip_ui::I18n::new(
                            flyclip_ui::Language::from_u8(frame.settings.language),
                            flyclip_core::system_is_chinese(),
                        );
                        let banner = if install_success {
                            flyclip_ui::Banner {
                                message: i18n.banner_installed(&ext_name),
                                is_error: false,
                            }
                        } else {
                            flyclip_ui::Banner {
                                message: i18n.banner_install_io_failed(&ext_name),
                                is_error: true,
                            }
                        };

                        let _ = handle.update(cx, |view, window, cx| {
                            view.set_install_dialog(None, cx);
                            view.set_banner(Some(banner), cx);
                            view.set_page(flyclip_ui::Page::Extensions, cx);
                            frame.publish(view, cx);
                            window.activate_window();
                        });
                    }
                });
            });
        } else if let Some(src_path) = req.file_path {
            self.pending_install = None;
            let install_res = flyclip_ext::registry::install_package(&src_path, &ext_dir);
            let install_success = install_res.is_ok();
            if let Err(ref e) = install_res {
                tracing::error!(
                    "could not install local extension package {}: {e}",
                    src_path.display()
                );
            } else {
                let ext_id = if let Some(id) = req.id.clone() {
                    id
                } else if let Ok((_, Some(id))) = flyclip_ext::registry::inspect_package(&src_path)
                {
                    id
                } else {
                    ext_name.clone()
                };
                self.settings.extension_order.retain(|id| id != &ext_id);
                self.settings.extension_order.insert(0, ext_id);
                self.persist();
            }

            // Reload all extensions into runtime and UI
            let (extensions, actions) = load_all(&self.settings);
            let options = flatten_options(&extensions, &self.settings.extension_options);
            self.extensions = extensions;
            self.actions = Arc::new(actions);
            self.options = Arc::new(options);
            self.reload_actions();

            let weak = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = weak.update(cx, |frame, cx| {
                    if let Some(handle) = frame.settings_window.as_ref() {
                        let i18n = flyclip_ui::I18n::new(
                            flyclip_ui::Language::from_u8(frame.settings.language),
                            flyclip_core::system_is_chinese(),
                        );
                        let banner = if install_success {
                            flyclip_ui::Banner {
                                message: i18n.banner_installed(&ext_name),
                                is_error: false,
                            }
                        } else {
                            flyclip_ui::Banner {
                                message: i18n.banner_install_io_failed(&ext_name),
                                is_error: true,
                            }
                        };

                        let _ = handle.update(cx, |view, window, cx| {
                            view.set_install_dialog(None, cx);
                            view.set_banner(Some(banner), cx);
                            view.set_page(flyclip_ui::Page::Extensions, cx);
                            frame.publish(view, cx);
                            window.activate_window();
                        });
                    }
                });
            });
        }
    }

    pub fn update_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        let Some(source_url) = self.settings.extension_sources.get(&id).cloned() else {
            return;
        };

        let req = crate::protocol::InstallRequest {
            name: entry.name.clone(),
            url: Some(source_url),
            data: None,
            id: Some(id),
            file_path: None,
        };

        self.show_install_dialog(req, cx);
    }

    pub fn cancel_install(&mut self, cx: &mut gpui::Context<AppFrame>) {
        self.pending_install = None;
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, _, cx| {
                        view.set_install_dialog(None, cx);
                    });
                }
            });
        });
    }

    /// Add a separator item into the extensions list.
    pub fn add_separator(&mut self, cx: &mut gpui::Context<AppFrame>) {
        static SEPARATOR_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let seq = SEPARATOR_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let unique_id = format!("{SEPARATOR_ID_PREFIX}{nanos}_{seq}");
        let entry = ExtensionEntry {
            path: std::path::PathBuf::new(),
            name: "Separator".into(),
            identifier: Some(unique_id.clone()),
            state: flyclip_ext::registry::ExtensionState::Enabled,
            action_count: 0,
            warnings: Vec::new(),
            error: None,
            extension: None,
        };
        self.extensions.push(entry);
        self.settings.extension_order = self.extensions.iter().map(entry_id).collect();
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    pub fn delete_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };

        let id = entry_id(entry);

        if is_separator(entry) {
            self.extensions.remove(index);
            self.settings.remove_extension(&id);
            self.persist();
            self.reload_actions();
            self.refresh_settings_window(cx);
            return;
        }

        if is_builtin(entry) {
            return;
        }

        let path = entry.path.clone();
        let id = entry_id(entry);
        let ext_name = entry.name.clone();

        tracing::info!("uninstalling extension: {} ({})", ext_name, path.display());

        let remove_res = remove_path_recursive(&path);
        let mut deletion_ok = remove_res.is_ok();

        // Also clean up any lingering archive files or matching directories in the same folder
        if let Some(parent) = path.parent() {
            if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                let _ = std::fs::remove_file(parent.join(format!("{stem}.flyclipextz")));
                let _ = std::fs::remove_file(parent.join(format!("{stem}.popclipextz")));
                let _ = remove_path_recursive(&parent.join(format!("{stem}.flyclipext")));
                let _ = remove_path_recursive(&parent.join(format!("{stem}.popclipext")));
            }
            let _ = std::fs::remove_file(parent.join(format!("{}.flyclipextz", entry.name)));
            let _ = std::fs::remove_file(parent.join(format!("{}.popclipextz", entry.name)));
            let _ = remove_path_recursive(&parent.join(format!("{}.flyclipext", entry.name)));
            let _ = remove_path_recursive(&parent.join(format!("{}.popclipext", entry.name)));
            if let Some(ref ext_id) = entry.identifier {
                let _ = std::fs::remove_file(parent.join(format!("{ext_id}.flyclipextz")));
                let _ = std::fs::remove_file(parent.join(format!("{ext_id}.popclipextz")));
                let _ = remove_path_recursive(&parent.join(format!("{ext_id}.flyclipext")));
                let _ = remove_path_recursive(&parent.join(format!("{ext_id}.popclipext")));
            }
        }

        if path.exists() {
            deletion_ok = false;
        }

        if deletion_ok {
            // Clean up settings references
            self.settings.remove_extension(&id);
            self.persist();
        }

        // Reload extensions
        let (extensions, actions) = load_all(&self.settings);
        let options = flatten_options(&extensions, &self.settings.extension_options);
        self.extensions = extensions;
        self.actions = Arc::new(actions);
        self.options = Arc::new(options);
        self.reload_actions();

        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let i18n = flyclip_ui::I18n::new(
                        flyclip_ui::Language::from_u8(frame.settings.language),
                        flyclip_core::system_is_chinese(),
                    );
                    let banner = if deletion_ok {
                        flyclip_ui::Banner {
                            message: i18n.banner_uninstalled(&ext_name),
                            is_error: false,
                        }
                    } else {
                        flyclip_ui::Banner {
                            message: i18n.banner_uninstall_failed(&ext_name),
                            is_error: true,
                        }
                    };

                    let _ = handle.update(cx, |view, window, cx| {
                        view.delete_dialog = None;
                        view.set_banner(Some(banner), cx);
                        view.set_page(flyclip_ui::Page::Extensions, cx);
                        frame.publish(view, cx);
                        window.activate_window();
                    });
                }
            });
        });
    }

    pub fn set_auto_trigger(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.auto_trigger = enabled;
        self.shared
            .auto_trigger
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.tray.set_auto_trigger(enabled);
        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn set_clipboard_fallback(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.clipboard_fallback = enabled;
        self.shared
            .clipboard_fallback
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn set_start_with_windows(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        match crate::autostart::set(enabled) {
            Ok(()) => {
                self.settings.start_with_windows = enabled;
                self.persist();
            }
            // Leave the switch where it was: showing it on when the registry
            // says otherwise would be a lie the user acts on.
            Err(e) => tracing::warn!("could not change the autostart entry: {e}"),
        }
        self.refresh_settings_window(cx);
    }

    pub fn toggle_extension(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        let Some(entry) = self.extensions.get_mut(index) else {
            return;
        };
        // A failed package has no working state to switch into.
        if matches!(entry.state, flyclip_ext::registry::ExtensionState::Failed) {
            return;
        }
        let id = entry_id(entry);
        let enabling = !entry.is_enabled();

        if enabling {
            entry.enable();
        } else {
            entry.disable();
        }
        // The switch is recorded in the settings file, not in the package:
        // the user's disk stays as they installed it. Built-ins go through
        // the same list — their identifiers are all flyclip's own.
        if enabling {
            self.settings.disabled_extensions.retain(|n| *n != id);
        } else {
            self.settings.disabled_extensions.push(id);
        }
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    /// Reorder an extension from its current index `from` to target insertion slot `to`.
    pub fn reorder_extension(&mut self, from: usize, to: usize, cx: &mut gpui::Context<AppFrame>) {
        if from >= self.extensions.len() || to > self.extensions.len() || from == to {
            return;
        }
        let item = self.extensions.remove(from);
        let insert_idx = if from < to {
            (to - 1).min(self.extensions.len())
        } else {
            to.min(self.extensions.len())
        };
        self.extensions.insert(insert_idx, item);
        self.settings.extension_order = self.extensions.iter().map(entry_id).collect();
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    /// An extension option changed: store it, and let the matching pipeline
    /// see the new value on the next selection.
    pub fn set_option(
        &mut self,
        index: usize,
        option: String,
        value: String,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        self.settings
            .extension_options
            .entry(id)
            .or_default()
            .insert(option, value);
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    pub fn set_extension_icon(
        &mut self,
        index: usize,
        icon: Option<String>,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        let Some(entry) = self.extensions.get(index) else {
            return;
        };
        let id = entry_id(entry);
        match icon {
            Some(ic) if !ic.trim().is_empty() => {
                self.settings.extension_icons.insert(id, ic);
            }
            _ => {
                self.settings.extension_icons.remove(&id);
            }
        }
        self.persist();
        self.reload_actions();
        self.refresh_settings_window(cx);
    }

    pub fn set_hold_trigger(&mut self, enabled: bool, cx: &mut gpui::Context<AppFrame>) {
        self.settings.hold_trigger = enabled;
        self.shared
            .hold_trigger
            .store(enabled, std::sync::atomic::Ordering::Release);
        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn open_extensions_dir(&self) {
        let Some(dir) = settings::extensions_dir() else {
            return;
        };
        // Created on demand: the folder is not worth making until someone goes
        // looking for it, but opening a path that does not exist just fails.
        if let Err(e) = std::fs::create_dir_all(&dir) {
            tracing::warn!("could not create {}: {e}", dir.display());
            return;
        }
        if let Err(e) = flyclip_exec::open_url(&dir.to_string_lossy()) {
            tracing::warn!("could not open {}: {e}", dir.display());
        }
    }

    pub fn set_theme(&mut self, mode: flyclip_ui::ThemeMode, cx: &mut gpui::Context<AppFrame>) {
        self.settings.theme = mode.as_u8();
        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn set_language(&mut self, lang: flyclip_ui::Language, cx: &mut gpui::Context<AppFrame>) {
        self.settings.language = lang.as_u8();
        let is_zh = match lang {
            flyclip_ui::Language::System => flyclip_core::system_is_chinese(),
            flyclip_ui::Language::Zh => true,
            flyclip_ui::Language::En => false,
        };
        flyclip_ext::set_preferred_language(if is_zh { "zh" } else { "en" });

        let (extensions, actions) = load_all(&self.settings);
        self.extensions = extensions;
        self.actions = Arc::new(actions);
        self.options = Arc::new(flatten_options(
            &self.extensions,
            &self.settings.extension_options,
        ));

        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn set_bar_offset(&mut self, offset: i32, cx: &mut gpui::Context<AppFrame>) {
        self.settings.bar_offset = offset.clamp(-200, 200);
        self.refresh_settings_window(cx);
        self.persist();
    }

    pub fn set_hotkey(&mut self, spec: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = spec.trim().to_string();

        // If the hotkey has not changed and is already active, do nothing
        if self.settings.hotkey == clean && self._hotkey.is_some() {
            return;
        }

        tracing::info!("updating passive capture hotkey to: {:?}", clean);

        // Release the old hotkey from the OS first so re-registering won't self-conflict
        drop(self._hotkey.take());

        self._hotkey = if clean.is_empty() {
            None
        } else {
            register_hotkey(&clean)
        };

        self.settings.hotkey = clean;
        self.persist();
        self.refresh_settings_window(cx);
    }

    pub fn add_excluded_app(&mut self, app: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = app.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if !self
            .settings
            .app_rules
            .iter()
            .any(|r| r.pattern.eq_ignore_ascii_case(&clean))
        {
            self.settings
                .app_rules
                .push(flyclip_core::AppRule::disabled(clean));
            self.shared
                .update_app_rules(self.settings.app_rules.clone());
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    pub fn set_app_rule_mode(
        &mut self,
        index: usize,
        mode: flyclip_core::AppCaptureMode,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        if let Some(rule) = self.settings.app_rules.get_mut(index) {
            rule.mode = mode;
            self.shared
                .update_app_rules(self.settings.app_rules.clone());
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    pub fn remove_excluded_app(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        if index < self.settings.app_rules.len() {
            self.settings.app_rules.remove(index);
            self.shared
                .update_app_rules(self.settings.app_rules.clone());
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    pub fn add_excluded_url(&mut self, url: String, cx: &mut gpui::Context<AppFrame>) {
        let clean = url.trim().to_string();
        if clean.is_empty() {
            return;
        }
        if !self
            .settings
            .excluded_urls
            .iter()
            .any(|u| u.eq_ignore_ascii_case(&clean))
        {
            self.settings.excluded_urls.push(clean);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    pub fn remove_excluded_url(&mut self, index: usize, cx: &mut gpui::Context<AppFrame>) {
        if index < self.settings.excluded_urls.len() {
            self.settings.excluded_urls.remove(index);
            self.persist();
            self.refresh_settings_window(cx);
        }
    }

    pub fn browse_exe_app(&mut self, cx: &mut gpui::Context<AppFrame>) {
        let is_zh = flyclip_ui::Language::from_u8(self.settings.language)
            .is_chinese(flyclip_core::system_is_chinese());

        let title = if is_zh {
            "选择要排除的应用程序 (.exe)"
        } else {
            "Select Application to Exclude (.exe)"
        };

        let dialog = rfd::AsyncFileDialog::new()
            .set_title(title)
            .add_filter("Executable (*.exe)", &["exe"])
            .pick_file();

        let weak = cx.entity().downgrade();
        cx.spawn(async move |_this, cx| {
            if let Some(file) = dialog.await {
                let path = file.path();
                if let Some(file_name) = path.file_name().and_then(|f| f.to_str()) {
                    let exe_name = file_name.to_ascii_lowercase();
                    let _ = weak.update(cx, |frame, cx| {
                        frame.add_excluded_app(exe_name, cx);
                    });
                }
            }
        })
        .detach();
    }

    /// Push the whole of the current state into the settings view.
    pub fn publish(&self, view: &mut SettingsView, cx: &mut gpui::Context<SettingsView>) {
        let sys_dark = flyclip_core::system_is_dark();
        let sys_zh = flyclip_core::system_is_chinese();
        let i18n = flyclip_ui::I18n::new(
            flyclip_ui::Language::from_u8(self.settings.language),
            sys_zh,
        );
        let is_zh = flyclip_ui::Language::from_u8(self.settings.language).is_chinese(sys_zh);

        view.auto_trigger = self.settings.auto_trigger;
        view.clipboard_fallback = self.settings.clipboard_fallback;
        view.hold_trigger = self.settings.hold_trigger;
        view.start_with_windows = self.settings.start_with_windows;
        view.hotkey = self.settings.hotkey.clone();
        view.bar_offset = self.settings.bar_offset;
        view.hotkey_active = self._hotkey.is_some();
        view.action_count = self.actions.len();
        view.set_theme_mode(
            flyclip_ui::ThemeMode::from_u8(self.settings.theme),
            sys_dark,
            cx,
        );
        view.set_language(
            flyclip_ui::Language::from_u8(self.settings.language),
            sys_zh,
            cx,
        );
        view.app_rules = self.settings.app_rules.clone();
        view.excluded_urls = self.settings.excluded_urls.clone();
        view.extensions = self
            .extensions
            .iter()
            .map(|entry| {
                let id = entry_id(entry);
                let kind = if is_separator(entry) {
                    flyclip_ui::ExtensionKind::Separator
                } else if is_builtin(entry) {
                    flyclip_ui::ExtensionKind::Builtin
                } else if let Some(url) = self.settings.extension_sources.get(&id) {
                    flyclip_ui::ExtensionKind::Online {
                        source_url: url.clone(),
                    }
                } else {
                    flyclip_ui::ExtensionKind::Local
                };

                let stored = self.settings.extension_options.get(&id);
                let custom_icon = self.settings.extension_icons.get(&id).cloned();
                let mut row = describe_row(entry, kind, custom_icon, &i18n, is_zh);
                // Fill the current option values in place; describe_row alone
                // cannot see the settings.
                if row.options.is_empty() {
                    row.options = option_fields(entry, &stored);
                } else {
                    for field in &mut row.options {
                        if let Some(value) = stored.and_then(|m| m.get(&field.id)) {
                            field.value = value.clone();
                        }
                    }
                }
                row
            })
            .collect();
        let active_ids: Vec<String> = self.extensions.iter().map(entry_id).collect();
        view.prune_option_inputs(&active_ids);
        view.clipboard_stood_down = flyclip_core::capture::clipboard::stood_down();
        cx.notify();
    }

    pub fn refresh_settings_window(&self, cx: &mut gpui::Context<AppFrame>) {
        let weak = cx.entity().downgrade();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |frame, cx| {
                if let Some(handle) = frame.settings_window.as_ref() {
                    let _ = handle.update(cx, |view, _, cx| {
                        frame.publish(view, cx);
                    });
                }
            });
        });
    }

    pub fn persist(&self) {
        let Some(path) = settings::config_path() else {
            tracing::warn!("APPDATA is not set; settings will not be saved");
            return;
        };
        if let Err(e) = self.settings.save(&path) {
            tracing::warn!("could not save settings to {}: {e}", path.display());
        }
    }
}
