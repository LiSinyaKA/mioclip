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
pub const FOLDER_ID_PREFIX: &str = "mioclip.folder.";

pub fn is_separator(entry: &ExtensionEntry) -> bool {
    entry_id(entry).starts_with("mioclip.separator")
}

pub fn is_folder(entry: &ExtensionEntry) -> bool {
    entry_id(entry).starts_with(FOLDER_ID_PREFIX)
}

/// Whether an entry is one of mioclip's own: built-ins carry no path, having
/// come from the embedded configs rather than a package on disk.
pub fn is_builtin(entry: &ExtensionEntry) -> bool {
    entry.path.as_os_str().is_empty() && !is_separator(entry) && !is_folder(entry)
}

/// One action on offer, plus where it came from.
#[derive(Clone)]
pub struct Offer {
    pub extension_id: String,
    pub action: CompiledAction,
    pub builtin: bool,
    pub is_separator: bool,
    pub custom_icon: Option<String>,
    pub options: Arc<HashMap<String, String>>,
    pub boolean_options: Arc<HashSet<String>>,
    pub number_options: Arc<HashSet<String>>,
    /// Option identifiers whose declared type is `secret` (excluded during JS module populate).
    pub secret_options: Arc<HashSet<String>>,
    pub item: Option<Arc<serde_json::Value>>,
    pub folder_children: Option<Vec<Offer>>,
}

/// Metadata for a dynamically populated PopClip JS module action/submenu button.
#[derive(Clone)]
pub struct ModuleLiveTarget {
    pub extension_id: String,
    pub source: mioclip_ext::ScriptSource,
    pub base: Option<std::path::PathBuf>,
    pub action_path: Vec<usize>,
    pub offer: Arc<Offer>,
    pub title: String,
    pub icon: Option<String>,
    pub stay_visible: bool,
    pub after: Option<mioclip_ext::Step>,
    pub has_primary: bool,
    pub dynamic_submenu: Vec<mioclip_exec::module_rt::DynamicModuleAction>,
}

/// Target dispatched when a live toolbar button is clicked.
#[derive(Clone)]
pub enum LiveAction {
    /// Index into the top-level `Offer` list.
    Top(usize),
    /// Child action inside a static YAML `submenu:` or user extension folder.
    Inline(Arc<Offer>),
    /// Dynamic item returned by QuickJS `mioclip.showMenu(items)`.
    DynamicMenuItem {
        extension_id: String,
        item: mioclip_exec::MenuItem,
    },
    /// Action dynamically populated from a PopClip JS module (`defineExtension` / `exports.actions`).
    ModuleAction(Box<ModuleLiveTarget>),
    /// On-screen `# popclip` / `// #popclip` snippet 1-click install button.
    InstallSnippet { raw: String, name: String },
}

/// One button currently on the bar.
#[derive(Clone)]
pub struct LiveButton {
    /// Target executed or navigated when clicked.
    pub target: LiveAction,
    /// What this button acts on: narrowed by requirements, then by regex.
    pub text: String,
    pub full_text: String,
    /// Optional rich HTML fragment captured from Windows `CF_HTML`.
    pub html: Option<String>,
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
    pub inline_offer: Option<Arc<Offer>>,
    pub options: Arc<HashMap<String, String>>,
    pub index: usize,
    pub text: String,
    pub full_text: String,
    pub html: Option<String>,
    pub deferred: Option<String>,
    /// The source process, when known — passed through to scripts.
    pub process: String,
    pub can_paste: bool,
    pub can_cut: bool,
    pub policy: mioclip_core::manifest::ProcessActionPolicy,
}

impl Job {
    pub fn active_offer(&self) -> Option<&Offer> {
        self.inline_offer
            .as_deref()
            .or_else(|| self.actions.get(self.index))
    }
}

impl LiveButton {
    pub fn offer<'a>(&'a self, actions: &'a [Offer]) -> Option<&'a Offer> {
        match &self.target {
            LiveAction::Top(idx) => actions.get(*idx),
            LiveAction::Inline(offer) => Some(offer.as_ref()),
            LiveAction::DynamicMenuItem { .. }
            | LiveAction::ModuleAction(_)
            | LiveAction::InstallSnippet { .. } => None,
        }
    }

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
        let (index, inline_offer) = match &self.target {
            LiveAction::Top(idx) => (*idx, None),
            LiveAction::Inline(offer) => (0, Some(Arc::clone(offer))),
            LiveAction::DynamicMenuItem { .. }
            | LiveAction::ModuleAction(_)
            | LiveAction::InstallSnippet { .. } => (usize::MAX, None),
        };
        Job {
            actions: Arc::clone(actions),
            inline_offer,
            options: Arc::clone(options),
            index,
            text: self.text.clone(),
            full_text: self.full_text.clone(),
            html: self.html.clone(),
            deferred: self.deferred.clone(),
            process: self.process.clone(),
            can_paste: self.can_paste,
            can_cut: self.can_cut,
            policy,
        }
    }
}
