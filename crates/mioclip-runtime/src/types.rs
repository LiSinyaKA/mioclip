use mioclip_ext::CompiledAction;
use mioclip_ext::registry::ExtensionEntry;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

/// The identity an extension is known by in settings: identifier when it has
/// one, display name otherwise.
pub fn entry_id(entry: &ExtensionEntry) -> String {
    entry
        .identifier
        .clone()
        .unwrap_or_else(|| entry.name.clone())
}

pub const SEPARATOR_ID_PREFIX: &str = "mioclip.separator.";

pub fn is_separator(entry: &ExtensionEntry) -> bool {
    entry_id(entry).starts_with("mioclip.separator")
}

/// Whether an entry is one of mioclip's own: built-ins carry no path, having
/// come from the embedded configs rather than a package on disk.
pub fn is_builtin(entry: &ExtensionEntry) -> bool {
    entry.path.as_os_str().is_empty() && !is_separator(entry)
}

/// One action on offer, plus where it came from.
pub struct Offer {
    pub extension_id: String,
    pub action: CompiledAction,
    pub builtin: bool,
    pub is_separator: bool,
    pub custom_icon: Option<String>,
    pub options: Arc<HashMap<String, String>>,
    pub boolean_options: Arc<HashSet<String>>,
    pub number_options: Arc<HashSet<String>>,
    pub item: Option<Arc<serde_json::Value>>,
}

/// One button currently on the bar.
pub struct LiveButton {
    /// Index into `AppFrame::actions`. Stored explicitly because the visible
    /// buttons are a filtered view — using a button's own position to index
    /// the action list would fire the wrong one as soon as any action failed
    /// to match.
    pub action: usize,
    /// What this button acts on: narrowed by requirements, then by regex.
    pub text: String,
    pub full_text: String,
    /// The source process, for scripts that branch on the app.
    pub process: String,
    /// The text is not read yet; this button must fetch it before running.
    ///
    /// Carries the process because that is the only thing the fetch needs and
    /// the foreground window may well have changed by the time it happens.
    pub deferred: Option<String>,
    pub can_paste: bool,
    pub can_cut: bool,
}

pub struct Job {
    pub actions: Arc<Vec<Offer>>,
    pub options: Arc<HashMap<String, String>>,
    pub index: usize,
    pub text: String,
    pub full_text: String,
    pub deferred: Option<String>,
    /// The source process, when known — passed through to scripts.
    pub process: String,
    pub can_paste: bool,
    pub can_cut: bool,
    pub policy: mioclip_core::manifest::ProcessActionPolicy,
}

impl LiveButton {
    pub fn job(&self, actions: &Arc<Vec<Offer>>, options: &Arc<HashMap<String, String>>) -> Job {
        self.job_with_action_policy(actions, options, Default::default())
    }

    pub fn job_with_policy(
        &self,
        actions: &Arc<Vec<Offer>>,
        options: &Arc<HashMap<String, String>>,
        staged_write_ms: Option<u32>,
        allow_ctrl_c: bool,
    ) -> Job {
        self.job_with_action_policy(
            actions,
            options,
            mioclip_core::manifest::ProcessActionPolicy {
                staged_write_ms,
                allow_ctrl_c,
                copy_shortcut: if allow_ctrl_c {
                    mioclip_core::manifest::CopyShortcut::CtrlC
                } else {
                    mioclip_core::manifest::CopyShortcut::None
                },
                ..Default::default()
            },
        )
    }

    pub fn job_with_action_policy(
        &self,
        actions: &Arc<Vec<Offer>>,
        options: &Arc<HashMap<String, String>>,
        policy: mioclip_core::manifest::ProcessActionPolicy,
    ) -> Job {
        Job {
            actions: Arc::clone(actions),
            options: Arc::clone(options),
            index: self.action,
            text: self.text.clone(),
            full_text: self.full_text.clone(),
            deferred: self.deferred.clone(),
            process: self.process.clone(),
            can_paste: self.can_paste,
            can_cut: self.can_cut,
            policy,
        }
    }
}
