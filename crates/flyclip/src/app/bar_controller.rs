//! Action Bar display, positioning, separator collapsing, and click/hover dispatch.

use std::sync::Arc;

use flyclip_core::{Anchor, Place, Selection, win as core_win};

use flyclip_ui::BarEntry;

use super::AppFrame;
use super::action_runner::run_job;
use super::extensions_loader::{compose, entry_for, flatten_options};
use super::types::LiveButton;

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

        if !flyclip_runtime::catalog::allowed(&self.settings, selection, is_hotkey) {
            return;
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
        let raw_entries =
            flyclip_runtime::catalog::match_actions(selection, &self.actions, &self.options)
                .into_iter()
                .map(|item| {
                    let entry = match &item {
                        None => BarEntry::separator(),
                        Some(btn) => {
                            let offer = &self.actions[btn.action];
                            entry_for(&offer.action, offer.builtin, offer.custom_icon.as_deref())
                        }
                    };
                    (entry, item)
                })
                .collect();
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
            button.job(&self.actions, &self.options)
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
