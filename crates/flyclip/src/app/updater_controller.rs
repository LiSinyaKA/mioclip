//! Update state belongs to the application, not the settings window.
use super::AppFrame;
use crate::{
    downloader::DownloadProgress,
    updater::{self, Ready, Update},
};
use flyclip_ui::UpdateDialogState as Dialog;
use gpui::Context;

#[derive(Default)]
pub(super) enum State {
    #[default]
    Idle,
    Checking,
    Available(Update),
    Downloading(Dialog),
    Ready(Ready),
}

enum Event {
    Progress(DownloadProgress),
    Complete(anyhow::Result<Ready>),
}

impl AppFrame {
    fn show_update(&self, dialog: Option<Dialog>, cx: &mut Context<Self>) {
        if let Some(handle) = self.settings_window {
            let checking = matches!(self.update, State::Checking);
            // Let the settings click handler release the view before updating it.
            cx.defer(move |cx| {
                let _ = handle.update(cx, |view, _, cx| {
                    view.update_checking = checking;
                    view.update_dialog = dialog;
                    cx.notify();
                });
            });
        }
    }

    pub fn check_update(&mut self, cx: &mut Context<Self>) {
        match &self.update {
            State::Checking => return,
            State::Downloading(progress) => return self.show_update(Some(progress.clone()), cx),
            State::Ready(_) => return self.show_update(Some(Dialog::ReadyToInstall), cx),
            _ => {}
        }
        self.update = State::Checking;
        self.show_update(None, cx);
        let current = env!("CARGO_PKG_VERSION");
        let (tx, rx) = async_channel::bounded(1);
        std::thread::spawn(move || {
            let _ = tx.send_blocking(updater::check_update(current));
        });
        cx.spawn(async move |weak, cx| {
            let result = rx
                .recv()
                .await
                .unwrap_or_else(|_| Err(anyhow::anyhow!("Update check stopped")));
            let _ = weak.update(cx, |frame, cx| {
                frame.update = State::Idle;
                let dialog = match result {
                    Ok(Some(update)) => {
                        let dialog = Dialog::UpdateAvailable {
                            current_version: current.into(),
                            latest_version: update.version.clone(),
                            html_url: update.release_url(),
                            release_notes: update.notes.clone(),
                            is_portable: update.portable,
                        };
                        frame.update = State::Available(update);
                        dialog
                    }
                    Ok(None) => Dialog::UpToDate {
                        version: current.into(),
                    },
                    Err(err) => Dialog::Error(format!("{err:#}")),
                };
                frame.show_update(Some(dialog), cx);
            });
        })
        .detach();
    }

    pub fn download_update(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.update, State::Available(_)) {
            return;
        }
        let State::Available(update) = std::mem::take(&mut self.update) else {
            return;
        };
        let version = update.version.clone();
        let initial = Dialog::Downloading {
            latest_version: version.clone(),
            percent: None,
            status: String::new(),
        };
        self.update = State::Downloading(initial.clone());
        self.show_update(Some(initial), cx);
        let (tx, rx) = async_channel::bounded(2);
        std::thread::spawn(move || {
            let result = update.download(|p| {
                let _ = tx.try_send(Event::Progress(p));
            });
            let _ = tx.send_blocking(Event::Complete(result));
        });
        cx.spawn(async move |weak, cx| {
            loop {
                let event = rx.recv().await.unwrap_or_else(|_| {
                    Event::Complete(Err(anyhow::anyhow!("Update download stopped")))
                });
                let done = matches!(event, Event::Complete(_));
                if weak
                    .update(cx, |frame, cx| {
                        let dialog = match event {
                            Event::Progress(p) => {
                                let dialog = Dialog::Downloading {
                                    latest_version: version.clone(),
                                    percent: p.percent,
                                    status: p.status,
                                };
                                frame.update = State::Downloading(dialog.clone());
                                dialog
                            }
                            Event::Complete(Ok(ready)) => {
                                frame.update = State::Ready(ready);
                                Dialog::ReadyToInstall
                            }
                            Event::Complete(Err(err)) => {
                                frame.update = State::Idle;
                                Dialog::Error(format!("{err:#}"))
                            }
                        };
                        frame.show_update(Some(dialog), cx);
                    })
                    .is_err()
                    || done
                {
                    break;
                }
            }
        })
        .detach();
    }

    pub fn install_update(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.update, State::Ready(_)) {
            return;
        }
        let State::Ready(ready) = std::mem::take(&mut self.update) else {
            return;
        };
        match ready.apply() {
            Ok(()) => cx.quit(),
            Err(e) => self.show_update(Some(Dialog::Error(format!("{e:#}"))), cx),
        }
    }

    pub fn open_release_url(&mut self, url: String, _cx: &mut Context<Self>) {
        let _ = flyclip_exec::open_url(&url);
    }
}
