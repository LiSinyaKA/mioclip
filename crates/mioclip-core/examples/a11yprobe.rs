//! What, if anything, does this app expose to accessibility?
//!
//! Established by measurement: a selection tool can show a bar for text in an
//! app that UI Automation reports as opaque, without the clipboard sequence
//! number moving at all (see `clipwatch`). So a path exists that does not
//! provoke a copy. This finds it.
//!
//!     cargo run -p mioclip-core --example a11yprobe
//!
//! Select some text in the app under test during the countdown, and leave the
//! mouse pointer inside the selection.
//!
//! Two interfaces are asked, because they are genuinely different questions.
//! UI Automation models a document with ranges; MSAA — the older interface,
//! which many hand-drawn apps implement and nothing else — models a container
//! with selected children. An app can answer one and not the other, and the
//! capture engine currently only asks the first.
//!
//! Everything prints as it goes, and every walk is bounded by both a count and
//! a deadline: a single slow cross-process call must not cost the whole report.

#[cfg(windows)]
mod win_main {
    use std::time::{Duration, Instant};

    use uiautomation::patterns::{
        UILegacyIAccessiblePattern, UISelectionPattern, UITextChildPattern, UITextPattern,
        UIValuePattern,
    };
    use uiautomation::{UIAutomation, UIElement, UITreeWalker};
    use windows::Win32::Foundation::POINT;
    use windows::Win32::System::Com::IDispatch;
    use windows::Win32::System::Variant::{VARENUM, VARIANT, VT_DISPATCH, VT_EMPTY, VT_I4};
    use windows::Win32::UI::Accessibility::{AccessibleObjectFromPoint, IAccessible};
    use windows::core::Interface;

    /// How long to wait before sampling, in seconds.
    const COUNTDOWN: u32 = 6;
    /// How far up the tree to report.
    const ANCESTORS: usize = 10;
    /// How far down, and how many siblings at each level. Breadth rather than
    /// depth: an app that hides its text usually hides it just below whatever the
    /// cursor resolves to.
    const DESCENDANT_DEPTH: usize = 3;
    const DESCENDANT_SIBLINGS: usize = 10;
    /// Ceiling on elements examined. A rich tree has thousands and the interesting
    /// ones are all near the cursor.
    const BUDGET: usize = 60;
    /// Ceiling on wall-clock time. An app slow to answer must not stall the report
    /// past the point of usefulness — partial output beats none, which is why every
    /// line prints as it is produced.
    const DEADLINE: Duration = Duration::from_secs(20);
    /// Longest string read from a text range.
    ///
    /// Never `-1`. Asking for an unbounded range against a container element can
    /// return the whole document, and doing that on the capture thread is what
    /// froze the app once already.
    const MAX_RANGE: i32 = 400;
    /// How much of any string to show.
    const SHOW_CHARS: usize = 60;

    struct Probe {
        budget: usize,
        started: Instant,
        found: Vec<(String, String, String)>,
    }

    impl Probe {
        fn spent(&mut self) -> bool {
            if self.budget == 0 {
                return true;
            }
            if self.started.elapsed() > DEADLINE {
                self.budget = 0;
                println!("\n(stopping: {DEADLINE:?} deadline reached)");
                return true;
            }
            self.budget -= 1;
            false
        }
    }

    pub(super) fn main() -> anyhow::Result<()> {
        println!("Select some text in the app you want to probe.");
        println!("Leave the mouse pointer inside the selection.\n");
        for remaining in (1..=COUNTDOWN).rev() {
            println!("  sampling in {remaining}...");
            std::thread::sleep(Duration::from_secs(1));
        }

        let cursor = mioclip_core::win::cursor_pos();
        let process = mioclip_core::win::foreground_window()
            .and_then(mioclip_core::win::process_name)
            .unwrap_or_else(|| "unknown".into());
        println!("\nprocess: {process}");
        println!("cursor:  ({}, {})", cursor.x, cursor.y);

        let mut probe = Probe {
            budget: BUDGET,
            started: Instant::now(),
            found: Vec::new(),
        };

        ui_automation(cursor, &mut probe)?;
        msaa(cursor, &mut probe);

        println!("\n--- verdict ---");
        if probe.found.is_empty() {
            println!("Nothing readable. This app exposes no selected text through");
            println!("either interface, and something other than accessibility is");
            println!("how other tools read it.");
        } else {
            println!(
                "{} source(s) returned text, no clipboard involved:",
                probe.found.len()
            );
            for (where_, how, text) in &probe.found {
                println!("  [{where_}] {how}: {}", show(text));
            }
            println!("\nThe one whose text matches what you selected is the tier to build.");
        }
        Ok(())
    }

    /// Everything UI Automation will say, around the cursor.
    fn ui_automation(cursor: mioclip_core::Point, probe: &mut Probe) -> anyhow::Result<()> {
        let automation = UIAutomation::new().or_else(|_| UIAutomation::new_direct())?;
        let point = uiautomation::types::Point::new(cursor.x, cursor.y);

        let Ok(element) = automation.element_from_point(point) else {
            println!("\n--- UI Automation ---\nno element at the cursor at all.");
            return Ok(());
        };

        println!("\n--- UI Automation: at the cursor ---");
        report(&element, "cursor", probe);

        println!("\n--- UI Automation: ancestors ---");
        if let Ok(walker) = automation.get_control_view_walker() {
            let mut current = element.clone();
            for depth in 1..=ANCESTORS {
                let Ok(parent) = walker.get_parent(&current) else {
                    break;
                };
                current = parent;
                report(&current, &format!("up {depth}"), probe);
            }

            // Downwards too, which the capture engine never does. `ElementFromPoint`
            // returns the deepest element that answers a hit test, and an app that
            // draws its own content answers at the container — so the thing actually
            // dragged across can sit below what the cursor resolved to, unreachable
            // by climbing.
            println!("\n--- UI Automation: descendants ---");
            descend(&walker, &element, 1, probe);
        }
        Ok(())
    }

    fn descend(walker: &UITreeWalker, element: &UIElement, depth: usize, probe: &mut Probe) {
        if depth > DESCENDANT_DEPTH || probe.budget == 0 {
            return;
        }
        let Ok(mut child) = walker.get_first_child(element) else {
            return;
        };
        for index in 0..DESCENDANT_SIBLINGS {
            report(&child, &format!("down {depth}.{index}"), probe);
            descend(walker, &child, depth + 1, probe);
            let Ok(next) = walker.get_next_sibling(&child) else {
                break;
            };
            child = next;
        }
    }

    /// One element: what it is, what it supports, and what that actually returns.
    ///
    /// The last part is the whole point. "Supports LegacyIAccessible" says nothing
    /// about whether the text is reachable; what `accSelection` returned does.
    fn report(element: &UIElement, where_: &str, probe: &mut Probe) {
        if probe.spent() {
            return;
        }

        let control = element
            .get_control_type()
            .map(|c| format!("{c:?}"))
            .unwrap_or_else(|_| "?".into());
        let name = element.get_name().unwrap_or_default();

        let mut supports: Vec<&str> = Vec::new();
        let mut yields: Vec<(String, String)> = Vec::new();

        if let Ok(pattern) = element.get_pattern::<UITextPattern>() {
            supports.push("Text");
            if let Ok(ranges) = pattern.get_selection() {
                for range in &ranges {
                    if let Ok(text) = range.get_text(MAX_RANGE)
                        && !text.trim().is_empty()
                    {
                        yields.push(("Text/GetSelection".into(), text));
                    }
                }
            }
        }

        // The MSAA bridge. `get_selection` here is `IAccessible::get_accSelection`,
        // which is exactly the question being asked.
        if let Ok(pattern) = element.get_pattern::<UILegacyIAccessiblePattern>() {
            supports.push("Legacy");
            if let Ok(selected) = pattern.get_selection() {
                for item in &selected {
                    let text = item
                        .get_pattern::<UIValuePattern>()
                        .and_then(|v| v.get_value())
                        .or_else(|_| item.get_name())
                        .unwrap_or_default();
                    if !text.trim().is_empty() {
                        yields.push(("Legacy/accSelection".into(), text));
                    }
                }
            }
            // Reported but distinguished from the above: an element's value is its
            // *whole* text, so a match here means the app models the text but not
            // the selection — a different dead end from exposing nothing.
            if let Ok(value) = pattern.get_value()
                && !value.trim().is_empty()
            {
                yields.push(("Legacy/value (whole element)".into(), value));
            }
        }

        if let Ok(pattern) = element.get_pattern::<UIValuePattern>() {
            supports.push("Value");
            if let Ok(value) = pattern.get_value()
                && !value.trim().is_empty()
            {
                yields.push(("Value (whole element)".into(), value));
            }
        }

        if let Ok(pattern) = element.get_pattern::<UISelectionPattern>() {
            supports.push("Selection");
            if let Ok(selected) = pattern.get_selection() {
                for item in &selected {
                    if let Ok(name) = item.get_name()
                        && !name.trim().is_empty()
                    {
                        yields.push(("Selection".into(), name));
                    }
                }
            }
        }

        // Present on a *child* of a text container: an app can expose the leaf
        // without exposing the container the walk would have found.
        if let Ok(pattern) = element.get_pattern::<UITextChildPattern>() {
            supports.push("TextChild");
            if let Ok(range) = pattern.get_text_range()
                && let Ok(text) = range.get_text(MAX_RANGE)
                && !text.trim().is_empty()
            {
                yields.push(("TextChild".into(), text));
            }
        }

        // Elements with nothing to say still get a line: the shape of the tree is
        // what tells you whether the app is opaque or merely unhelpful.
        let supports = if supports.is_empty() {
            "none".to_string()
        } else {
            supports.join(",")
        };
        println!("[{where_:<10}] {control:<14} supports={supports}");
        if !name.trim().is_empty() {
            println!("{:13} name: {}", "", show(&name));
        }
        for (how, text) in yields {
            println!("{:13} {how}: {}", "", show(&text));
            probe.found.push((where_.to_string(), how, text));
        }
    }

    /// The older interface, asked directly rather than through UIA's bridge.
    ///
    /// Worth asking separately: the bridge only wraps what UIA's tree already
    /// contains, and an app can answer `WM_GETOBJECT` with detail that never
    /// surfaces as UIA elements.
    fn msaa(cursor: mioclip_core::Point, probe: &mut Probe) {
        println!("\n--- MSAA (oleacc), directly at the cursor ---");

        let mut acc: Option<IAccessible> = None;
        let mut child = VARIANT::default();
        // SAFETY: writes the interface pointer and the child id for the cursor
        // position; both outputs are owned by us afterwards.
        let taken = unsafe {
            AccessibleObjectFromPoint(
                POINT {
                    x: cursor.x,
                    y: cursor.y,
                },
                &mut acc,
                &mut child,
            )
        };
        let Some(acc) = (if taken.is_ok() { acc } else { None }) else {
            println!("no accessible object at the cursor.");
            return;
        };

        describe_accessible(&acc, &child, "at cursor", probe);

        // The question this whole section exists for.
        // SAFETY: a documented method on a valid interface pointer.
        let selection = match unsafe { acc.accSelection() } {
            Ok(v) => v,
            Err(e) => {
                println!("accSelection failed: {e}");
                return;
            }
        };

        // SAFETY: reading the tag before the payload, and only the payload the tag
        // names.
        let vt = unsafe { VARENUM(selection.Anonymous.Anonymous.vt.0) };
        if vt == VT_EMPTY {
            println!("accSelection: nothing selected (VT_EMPTY)");
            return;
        }
        if vt == VT_I4 {
            // SAFETY: the tag says this is the i32 arm.
            let id = unsafe { selection.Anonymous.Anonymous.Anonymous.lVal };
            println!("accSelection: child id {id}");
            describe_accessible(&acc, &VARIANT::from(id), "accSelection", probe);
            return;
        }
        if vt == VT_DISPATCH {
            // SAFETY: the tag says this is the IDispatch arm.
            let dispatch: Option<IDispatch> =
                unsafe { (*selection.Anonymous.Anonymous.Anonymous.pdispVal).clone() };
            match dispatch.as_ref().map(|d| d.cast::<IAccessible>()) {
                Some(Ok(selected)) => {
                    println!("accSelection: one selected object");
                    describe_accessible(&selected, &VARIANT::from(0i32), "accSelection", probe);
                }
                _ => println!("accSelection: an object that is not an IAccessible"),
            }
            return;
        }
        println!("accSelection: returned a {vt:?}, which this probe does not unpack");
    }

    fn describe_accessible(acc: &IAccessible, child: &VARIANT, where_: &str, probe: &mut Probe) {
        // SAFETY: documented methods on a valid interface pointer; each returns an
        // owned BSTR or an error.
        let name = unsafe { acc.get_accName(child) }
            .map(|b| b.to_string())
            .unwrap_or_default();
        let value = unsafe { acc.get_accValue(child) }
            .map(|b| b.to_string())
            .unwrap_or_default();

        println!("[{where_:<10}] MSAA");
        if !name.trim().is_empty() {
            println!("{:13} accName: {}", "", show(&name));
        }
        if !value.trim().is_empty() {
            println!("{:13} accValue: {}", "", show(&value));
            probe
                .found
                .push((where_.to_string(), "MSAA/accValue".into(), value.clone()));
        }
        if name.trim().is_empty() && value.trim().is_empty() {
            println!("{:13} nothing", "");
        }
    }

    fn show(text: &str) -> String {
        let flat: String = text
            .chars()
            .map(|c| if c.is_control() { '·' } else { c })
            .collect();
        let flat = flat.trim();
        if flat.chars().count() > SHOW_CHARS {
            let head: String = flat.chars().take(SHOW_CHARS).collect();
            format!("{head:?}… ({} chars)", flat.chars().count())
        } else {
            format!("{flat:?}")
        }
    }
}

#[cfg(windows)]
fn main() -> anyhow::Result<()> {
    win_main::main()
}

#[cfg(not(windows))]
fn main() {
    eprintln!("a11yprobe is a Windows-only diagnostic example.");
}
