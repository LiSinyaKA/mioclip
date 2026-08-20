//! Action Bar display, positioning, separator collapsing, and click/hover dispatch.

use std::sync::Arc;

use flyclip_core::{Anchor, Place, Selection, win as core_win};
use flyclip_ext::requirement::Context;
use flyclip_ui::BarEntry;

use super::AppFrame;
use super::action_runner::run_job;
use super::extensions_loader::{compose, entry_for, flatten_options};
use super::types::{Job, LiveButton};

/// Collapse adjacent, leading, and trailing separators from a sequence of raw entries.
///
/// Ensures that the visible Action Bar never begins with a separator, ends with a separator,
/// or contains consecutive duplicate separators.
pub fn collapse_separators(
    raw_entries: Vec<(BarEntry, Option<LiveButton>)>,
) -> (Vec<BarEntry>, Vec<LiveButton>) {
    let mut entries = Vec::new();
    let mut live = Vec::new();
    let mut prev_was_separator = true; // Drop leading separators

    for (entry, live_btn) in raw_entries {
        if entry.is_separator {
            if !prev_was_separator {
                entries.push(entry);
                prev_was_separator = true;
            }
        } else if let Some(btn) = live_btn {
            entries.push(entry);
            live.push(btn);
            prev_was_separator = false;
        }
    }

    if let Some(last) = entries.last() {
        if last.is_separator {
            entries.pop();
        }
    }

    (entries, live)
}

impl AppFrame {
    /// Match the selection against every action and show the survivors.
    pub fn show_bar(
        &mut self,
        selection: &Selection,
        is_hotkey: bool,
        cx: &mut gpui::Context<AppFrame>,
    ) {
        // A stale tooltip from the previous selection must not outlive it.
        if let Some(tooltip) = &self.tooltip {
            tooltip.hide();
        }

        if !is_hotkey {
            // 1. Check Application Rules (Disabled mode)
            // Primary exclusion happens in Engine::capture() on the capture thread.
            // This UI-side check serves as defense-in-depth against settings sync latency.
            if !self.settings.app_rules.is_empty()
                && flyclip_core::match_app_rule(&selection.process, &self.settings.app_rules)
                    == Some(flyclip_core::AppCaptureMode::Disabled)
            {
                tracing::info!(
                    process = %selection.process,
                    "selection suppressed by disabled app rule"
                );
                return;
            }

            // 2. Check Excluded Websites / URLs rules (only if user configured excluded urls)
            if !self.settings.excluded_urls.is_empty() {
                let hwnd = windows::Win32::Foundation::HWND(selection.hwnd as *mut _);

                // 2a. Browser Page Exclusion (via active tab URL & window title)
                if flyclip_core::win::is_browser_window(hwnd, &selection.process) {
                    let window_title = flyclip_core::win::window_title(hwnd);

                    // Fast check: see if window title alone matches
                    if flyclip_core::is_browser_page_excluded(
                        None,
                        &window_title,
                        &self.settings.excluded_urls,
                    ) {
                        tracing::info!(
                            title = %window_title,
                            "selection suppressed by excluded browser website rule (matched window title)"
                        );
                        return;
                    }

                    // Otherwise query active browser address bar URL
                    let url = flyclip_core::win::active_browser_url(hwnd, &selection.process);
                    if flyclip_core::is_browser_page_excluded(
                        url.as_deref(),
                        &window_title,
                        &self.settings.excluded_urls,
                    ) {
                        tracing::info!(
                            url = ?url,
                            title = %window_title,
                            "selection suppressed by excluded browser website rule"
                        );
                        return;
                    }
                }
            }
        }

        if selection.deferred {
            tracing::debug!(
                process = %selection.process,
                "selection arrived (non-UIA app detected, using deferred mode: text will be captured upon action click)"
            );
        } else {
            tracing::debug!(
                process = %selection.process,
                method = ?selection.method,
                pos_level = ?selection.pos_level,
                chars = selection.text.chars().count(),
                text = %selection.text,
                mouse = ?(
                    selection.mouse_start.x, selection.mouse_start.y,
                    selection.mouse_end.x, selection.mouse_end.y,
                ),
                text_rect = ?(
                    selection.start_top.x, selection.start_top.y,
                    selection.end_bottom.x, selection.end_bottom.y,
                ),
                "selection arrived (UIA text captured immediately)"
            );
        }
        let context = Context {
            can_cut: selection.can_cut(),
            can_paste: selection.can_paste(),
            options: &self.options,
            ..Context::default()
        };

        let mut raw_entries: Vec<(BarEntry, Option<LiveButton>)> = Vec::new();

        if selection.deferred {
            // When text capture is deferred (non-UIA apps like WeChat/Notepad++),
            // only offer general text actions (Copy, Search, Translate, etc.).
            // Do not show specialized actions like "Open Link", "Email", "Path",
            // or regex-matched tools on arbitrary non-URL text.
            for (index, offer) in self.actions.iter().enumerate() {
                if offer.is_separator {
                    raw_entries.push((BarEntry::separator(), None));
                } else if offer.action.matcher.is_unconditional_text()
                    && offer.action.matcher.app_allows(&selection.process)
                {
                    raw_entries.push((
                        entry_for(&offer.action, offer.builtin, offer.custom_icon.as_deref()),
                        Some(LiveButton {
                            action: index,
                            text: String::new(),
                            full_text: String::new(),
                            process: selection.process.clone(),
                            deferred: Some(selection.process.clone()),
                            can_paste: selection.can_paste(),
                            can_cut: selection.can_cut(),
                        }),
                    ));
                }
            }
        } else {
            for (index, offer) in self.actions.iter().enumerate() {
                if offer.is_separator {
                    raw_entries.push((BarEntry::separator(), None));
                } else {
                    let Some(hit) = offer.action.matcher.evaluate(
                        &selection.text,
                        &selection.process,
                        &context,
                    ) else {
                        continue;
                    };
                    raw_entries.push((
                        entry_for(&offer.action, offer.builtin, offer.custom_icon.as_deref()),
                        Some(LiveButton {
                            action: index,
                            text: hit.matched,
                            full_text: selection.text.clone(),
                            process: selection.process.clone(),
                            deferred: None,
                            can_paste: selection.can_paste(),
                            can_cut: selection.can_cut(),
                        }),
                    ));
                }
            }
        }

        // Collapse adjacent, leading, and trailing separators
        let (entries, live) = collapse_separators(raw_entries);
        self.live = live;

        if entries.is_empty() {
            tracing::debug!("no action matched this selection; nothing to show");
            if let Some(tooltip) = &self.tooltip {
                tooltip.hide();
            }
            self.bar.hide();
            return;
        }

        let shown = entries.len();
        self.bar.set_actions(entries, cx);
        let anchor = selection
            .anchor(self.settings.bar_offset)
            .unwrap_or_else(|| Anchor::at(core_win::cursor_pos(), Place::Below));
        self.bar.show_at(anchor);
        tracing::debug!(
            actions = shown,
            text = %selection.text,
            chars = selection.text.chars().count(),
            x = anchor.x,
            avoid = ?(anchor.avoid_top, anchor.avoid_bottom),
            place = ?anchor.place,
            "bar shown"
        );
    }

    /// A button was hovered, or the hover left the bar. The tooltip follows.
    pub fn bar_hover_changed(&mut self, title: Option<String>, cx: &mut gpui::Context<AppFrame>) {
        match title {
            // Hiding the bar does not fire the hover-leave the tooltip would
            // need, so anything that changes the bar hides the tooltip too —
            // here, on clicks, on dismiss, on a new selection.
            Some(title) => {
                if self.tooltip.is_none() {
                    match flyclip_ui::Tooltip::open(cx) {
                        Ok(tip) => self.tooltip = Some(tip),
                        Err(e) => tracing::warn!("could not open tooltip window: {e}"),
                    }
                }
                if let Some(tooltip) = &self.tooltip {
                    tooltip.show_below(self.bar.placed_rect(), &title, cx);
                }
            }
            None => {
                if let Some(tooltip) = &self.tooltip {
                    tooltip.hide();
                }
            }
        }
    }

    /// A bar button was clicked.
    ///
    /// Lifts everything the action needs into owned values, then leaves the UI
    /// thread. Running here would freeze the bar — and if the target app
    /// happened to be flyclip itself, deadlock outright.
    pub fn bar_clicked(&mut self, index: usize, _cx: &mut gpui::Context<AppFrame>) {
        let job = {
            let Some(button) = self.live.get(index) else {
                return;
            };
            if self.actions.get(button.action).is_none() {
                return;
            };
            if !self.actions[button.action].action.stay_visible {
                if let Some(tooltip) = &self.tooltip {
                    tooltip.hide();
                }
                self.bar.hide();
            }
            Job {
                actions: Arc::clone(&self.actions),
                options: Arc::clone(&self.options),
                index: button.action,
                text: button.text.clone(),
                full_text: button.full_text.clone(),
                deferred: button.deferred.clone(),
                process: button.process.clone(),
                can_paste: button.can_paste,
                can_cut: button.can_cut,
            }
        };

        tracing::debug!(
            action = %job.actions[job.index].action.title,
            text = %job.text,
            full_text = %job.full_text,
            process = %job.process,
            "executing extension action"
        );

        // Read now, on the click: by the time the worker starts the user has
        // let go.
        let modifiers = flyclip_exec::current_modifiers();
        let spawned = std::thread::Builder::new()
            .name("flyclip-action".into())
            .stack_size(512 * 1024)
            .spawn(move || run_job(job, modifiers));
        if let Err(e) = spawned {
            tracing::warn!("could not start the action thread: {e}");
        }
    }

    /// Recompose the action list from the extension entries, in their order.
    ///
    /// Called whenever that order changes, so the next selection offers the
    /// buttons in the arrangement the user just chose. Anything the current
    /// bar is showing is dropped: its buttons index into the old list.
    pub fn reload_actions(&mut self) {
        // Options feed matching (`option-foo=bar`) and URL expansion, so they
        // are recomputed alongside the action list they help decide.
        self.options = Arc::new(flatten_options(
            &self.extensions,
            &self.settings.extension_options,
        ));
        self.actions = Arc::new(compose(&self.extensions, &self.settings.extension_icons));
        self.live.clear();
        self.live.shrink_to_fit();
        if let Some(tooltip) = &self.tooltip {
            tooltip.hide();
        }
        self.bar.hide();
    }
}
