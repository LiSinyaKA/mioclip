//! Memory profiling tool using dhat to analyze heap allocations across FlyClip components.

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

use flyclip_core::Selection;

fn main() {
    let _profiler = dhat::Profiler::new_heap();

    println!("============================================================");
    println!("        FlyClip Memory Allocation Profiler (dhat)           ");
    println!("============================================================");

    // 1. Profile Settings subsystem
    println!("\n[1/4] Profiling Settings subsystem...");
    let settings_start = dhat::HeapStats::get();
    let _app_rules = [
        flyclip_core::AppRule {
            pattern: "code.exe".into(),
            mode: flyclip_core::AppCaptureMode::PureUia,
        },
        flyclip_core::AppRule {
            pattern: "notepad.exe".into(),
            mode: flyclip_core::AppCaptureMode::Disabled,
        },
    ];
    let settings_end = dhat::HeapStats::get();
    print_stats("Settings & Rules State", &settings_start, &settings_end);

    // 2. Profile Built-in Extensions & Compilation
    println!("\n[2/4] Profiling Built-in Extensions & Action Compilation...");
    let ext_start = dhat::HeapStats::get();
    let builtins = [
        (
            "flyclip.open-link",
            r#"{ "name": "Open Link", "actions": [{ "title": "Open Link", "icon": "link", "url": "{flyclip text}", "requirements": ["url"] }] }"#,
        ),
        (
            "flyclip.search",
            r#"{ "name": "Search", "options": [{ "identifier": "engine", "type": "multiple", "values": ["https://www.bing.com/search?q=", "https://www.google.com/search?q="], "default value": "https://www.bing.com/search?q=" }], "actions": [{ "title": "Search", "icon": "search", "url": "{flyclip option engine}{flyclip text}", "clean query": true }] }"#,
        ),
        (
            "flyclip.copy",
            r#"{ "name": "Copy", "actions": [{ "title": "Copy", "icon": "copy", "command": "copy" }] }"#,
        ),
        (
            "flyclip.paste",
            r#"{ "name": "Paste", "actions": [{ "title": "Paste", "icon": "paste", "command": "paste", "requirements": ["paste"] }] }"#,
        ),
        (
            "flyclip.upper",
            r#"{ "name": "Uppercase", "actions": [{ "title": "Uppercase", "icon": "upper", "command": "upper", "after": "paste-result" }] }"#,
        ),
        (
            "flyclip.lower",
            r#"{ "name": "Lowercase", "actions": [{ "title": "Lowercase", "icon": "lower", "command": "lower", "after": "paste-result" }] }"#,
        ),
        (
            "flyclip.mail",
            r#"{ "name": "Send Email", "actions": [{ "title": "Send Email", "icon": "mail", "command": "mail", "requirements": ["email"] }] }"#,
        ),
    ];

    let mut parsed_extensions = Vec::new();
    let mut compiled_actions = Vec::new();
    for (id, json_str) in builtins {
        let val: serde_json::Value = serde_json::from_str(json_str).unwrap();
        let built = flyclip_ext::model::Extension::from_value(&val).unwrap();
        let compiled = flyclip_ext::compile_extension_in(&built.extension, None).unwrap();
        parsed_extensions.push((id, built.extension));
        compiled_actions.extend(compiled.actions);
    }
    let ext_end = dhat::HeapStats::get();
    println!(
        "  -> Parsed {} extension packages, compiled {} actions",
        parsed_extensions.len(),
        compiled_actions.len()
    );
    print_stats("Extension Engine", &ext_start, &ext_end);

    // 3. Profile Selection Matching Pipeline
    println!("\n[3/4] Profiling Selection Matching & URL Extraction...");
    let match_start = dhat::HeapStats::get();
    let mut matched_total = 0;
    let sample_texts = [
        "https://github.com/flyclip-app/flyclip/issues/123",
        "Hello World, this is a normal sentence to copy and translate.",
        "let x: Vec<String> = vec![\"hello\".into(), \"world\".into()];",
        "user@example.com",
        "127.0.0.1:8080/api/v1/query?q=rust+memory+profiling",
    ];

    let flat_options = std::collections::HashMap::new();

    for text in sample_texts {
        let selection = Selection {
            text: text.into(),
            deferred: false,
            process: "chrome.exe".into(),
            method: flyclip_core::CaptureMethod::UiAutomation,
            pos_level: flyclip_core::PosLevel::SelFull,
            start_top: flyclip_core::Point { x: 100, y: 100 },
            start_bottom: flyclip_core::Point { x: 100, y: 130 },
            end_top: flyclip_core::Point { x: 300, y: 100 },
            end_bottom: flyclip_core::Point { x: 300, y: 130 },
            mouse_start: flyclip_core::Point { x: 100, y: 115 },
            mouse_end: flyclip_core::Point { x: 300, y: 115 },
            hwnd: 0,
            trigger_kind: Some(flyclip_core::hook::gesture::TriggerKind::Drag),
            is_editable: false,
        };

        for action in &compiled_actions {
            let req_ctx = flyclip_ext::requirement::Context {
                has_formatting: false,
                options: &flat_options,
                can_paste: false,
                can_cut: false,
            };
            if let Some(m) = action
                .matcher
                .evaluate(&selection.text, &selection.process, &req_ctx)
                && !m.matched.is_empty()
            {
                matched_total += 1;
            }
        }
    }
    let match_end = dhat::HeapStats::get();
    println!(
        "  -> Evaluated matching across {} actions for {} sample texts (matches: {})",
        compiled_actions.len(),
        sample_texts.len(),
        matched_total
    );
    print_stats("Matching Pipeline", &match_start, &match_end);

    // 4. Profile UI Assets & SVG Icons
    println!("\n[4/4] Profiling UI Assets & Vector Icon Registry...");
    let ui_start = dhat::HeapStats::get();
    let assets = flyclip_ui::assets::Assets;
    use gpui::AssetSource;
    let icon_list = assets.list("icons/").unwrap();
    let mut total_svg_bytes = 0;
    for icon_name in &icon_list {
        if let Ok(Some(bytes)) = assets.load(icon_name) {
            total_svg_bytes += bytes.len();
        }
    }
    let ui_end = dhat::HeapStats::get();
    println!(
        "  -> Loaded {} embedded icons ({} bytes raw data in .rdata)",
        icon_list.len(),
        total_svg_bytes
    );
    print_stats("UI Assets", &ui_start, &ui_end);

    println!("\n============================================================");
    let total_stats = dhat::HeapStats::get();
    println!(
        "TOTAL LIVE HEAP AT SHUTDOWN: {} bytes ({:.2} KB / {:.4} MB)",
        total_stats.curr_bytes,
        total_stats.curr_bytes as f64 / 1024.0,
        total_stats.curr_bytes as f64 / (1024.0 * 1024.0)
    );
    println!(
        "PEAK HEAP ALLOCATED:         {} bytes ({:.2} KB / {:.4} MB)",
        total_stats.max_bytes,
        total_stats.max_bytes as f64 / 1024.0,
        total_stats.max_bytes as f64 / (1024.0 * 1024.0)
    );
    println!(
        "TOTAL ALLOCATIONS COUNT:     {} blocks",
        total_stats.total_blocks
    );
    println!("============================================================\n");
}

fn print_stats(name: &str, start: &dhat::HeapStats, end: &dhat::HeapStats) {
    let diff_bytes = end.curr_bytes as i64 - start.curr_bytes as i64;
    let diff_blocks = end.total_blocks - start.total_blocks;
    println!(
        "  [{name}] Net Heap delta: {:+} bytes ({:+.2} KB), Allocations: +{} blocks",
        diff_bytes,
        diff_bytes as f64 / 1024.0,
        diff_blocks
    );
}
