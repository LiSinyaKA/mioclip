use criterion::{black_box, criterion_group, criterion_main, Criterion};
use flyclip_core::rules::{glob_match, is_browser_page_excluded, is_url_excluded, matches_excluded_app};

fn bench_url_rules(c: &mut Criterion) {
    let mut group = c.benchmark_group("url_rules");

    let mixed_rules = vec![
        "figma.com".to_string(),
        "*.github.com".to_string(),
        "!docs.figma.com".to_string(),
        "github.com/*/edit/*".to_string(),
        "regex:.*notion\\.site/p/.*".to_string(),
        "canva.com".to_string(),
        "linear.app".to_string(),
    ];

    group.bench_function("exact_domain_match", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://figma.com/design/sample-project"),
                black_box(&mixed_rules),
            )
        })
    });

    group.bench_function("wildcard_domain_match", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://gist.github.com/user/12345"),
                black_box(&mixed_rules),
            )
        })
    });

    group.bench_function("whitelist_exception_override", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://docs.figma.com/guide/getting-started"),
                black_box(&mixed_rules),
            )
        })
    });

    group.bench_function("regex_cached_match", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://www.notion.site/p/my-notes-123"),
                black_box(&mixed_rules),
            )
        })
    });

    // 100 realistic website rules simulating heavy user configuration
    let mut large_rules = Vec::with_capacity(100);
    for i in 0..100 {
        large_rules.push(format!("*.domain-{i}.com"));
    }
    large_rules.push("figma.com".to_string());

    group.bench_function("large_100_rules_hit", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://figma.com/file/xyz"),
                black_box(&large_rules),
            )
        })
    });

    group.bench_function("large_100_rules_miss", |b| {
        b.iter(|| {
            is_url_excluded(
                black_box("https://unrelated-awesome-site.org/page"),
                black_box(&large_rules),
            )
        })
    });

    group.finish();
}

fn bench_glob(c: &mut Criterion) {
    let mut group = c.benchmark_group("glob_matching");

    group.bench_function("ascii_glob_match", |b| {
        b.iter(|| {
            glob_match(
                black_box("*.github.com"),
                black_box("api.subdomain.github.com"),
            )
        })
    });

    group.bench_function("ascii_glob_deep_path", |b| {
        b.iter(|| {
            glob_match(
                black_box("github.com/*/edit/*"),
                black_box("github.com/flyclip-app/flyclip/edit/main/README.md"),
            )
        })
    });

    group.bench_function("unicode_glob_match", |b| {
        b.iter(|| {
            glob_match(
                black_box("文件夹*文档"),
                black_box("文件夹核心项目工作文档"),
            )
        })
    });

    group.finish();
}

fn bench_app_rules(c: &mut Criterion) {
    let mut group = c.benchmark_group("app_rules");

    let app_rules = vec![
        "code.exe".to_string(),
        "photoshop".to_string(),
        "*game*".to_string(),
        "sublime_text.exe".to_string(),
        "windows_terminal".to_string(),
    ];

    group.bench_function("exact_app_match", |b| {
        b.iter(|| {
            matches_excluded_app(
                black_box("Code.exe"),
                black_box(&app_rules),
            )
        })
    });

    group.bench_function("wildcard_app_match", |b| {
        b.iter(|| {
            matches_excluded_app(
                black_box("EpicGameLauncher.exe"),
                black_box(&app_rules),
            )
        })
    });

    group.finish();
}

fn bench_browser_page_title_fallback(c: &mut Criterion) {
    let mut group = c.benchmark_group("browser_fallback");

    let rules = vec![
        "*.github.com".to_string(),
        "figma.com".to_string(),
        "!docs.figma.com".to_string(),
    ];

    group.bench_function("title_heuristic_match", |b| {
        b.iter(|| {
            is_browser_page_excluded(
                black_box(None),
                black_box("flyclip · GitHub - Google Chrome"),
                black_box(&rules),
            )
        })
    });

    group.finish();
}

criterion_group!(
    benches,
    bench_url_rules,
    bench_glob,
    bench_app_rules,
    bench_browser_page_title_fallback
);
criterion_main!(benches);
