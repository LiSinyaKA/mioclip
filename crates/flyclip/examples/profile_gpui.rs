//! Memory profiling tool using dhat to analyze GPUI window & UI subsystem heap allocations.

#[global_allocator]
static ALLOC: dhat::Alloc = dhat::Alloc;

fn main() {
    let _profiler = dhat::Profiler::new_heap();

    println!("============================================================");
    println!("        FlyClip GPUI UI Subsystem Profiler (dhat)           ");
    println!("============================================================");

    let start_stats = dhat::HeapStats::get();

    gpui_platform::application()
        .with_assets(flyclip_ui::assets::Assets)
        .run(move |cx| {
            let app_stats = dhat::HeapStats::get();
            println!("\n[1/3] Profiling GPUI Application initialization...");
            print_stats("GPUI App Engine", &start_stats, &app_stats);

            // Open Action Bar Window
            let bar_start = dhat::HeapStats::get();
            let _bar = flyclip_ui::Bar::open(cx);
            let bar_end = dhat::HeapStats::get();
            println!("\n[2/3] Profiling Action Bar Window creation...");
            print_stats("Action Bar Window", &bar_start, &bar_end);

            // Open Tooltip Window
            let tip_start = dhat::HeapStats::get();
            let _tip = flyclip_ui::Tooltip::open(cx);
            let tip_end = dhat::HeapStats::get();
            println!("\n[3/3] Profiling Tooltip Window creation...");
            print_stats("Tooltip Window", &tip_start, &tip_end);

            println!("\n============================================================");
            let total_stats = dhat::HeapStats::get();
            println!(
                "TOTAL RUST HEAP (INCLUDING GPUI & 2 WINDOWS): {} bytes ({:.2} KB / {:.2} MB)",
                total_stats.curr_bytes,
                total_stats.curr_bytes as f64 / 1024.0,
                total_stats.curr_bytes as f64 / (1024.0 * 1024.0)
            );
            println!(
                "PEAK RUST HEAP ALLOCATED:                     {} bytes ({:.2} KB / {:.2} MB)",
                total_stats.max_bytes,
                total_stats.max_bytes as f64 / 1024.0,
                total_stats.max_bytes as f64 / (1024.0 * 1024.0)
            );
            println!(
                "TOTAL BLOCKS:                                 {} blocks",
                total_stats.total_blocks
            );
            println!("============================================================\n");

            cx.quit();
        });
}

fn print_stats(name: &str, start: &dhat::HeapStats, end: &dhat::HeapStats) {
    let diff_bytes = end.curr_bytes as i64 - start.curr_bytes as i64;
    let diff_blocks = end.total_blocks - start.total_blocks;
    println!(
        "  [{name}] Net Heap delta: {:+} bytes ({:+.2} KB / {:+.3} MB), Allocations: +{} blocks",
        diff_bytes,
        diff_bytes as f64 / 1024.0,
        diff_bytes as f64 / (1024.0 * 1024.0),
        diff_blocks
    );
}
