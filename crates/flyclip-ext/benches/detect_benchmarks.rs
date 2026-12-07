use criterion::{Criterion, criterion_group, criterion_main};
use flyclip_ext::detect::{
    find_urls, is_only_url, is_valid_url, normalize_url, normalize_validated_url,
};
use flyclip_ext::tld::{is_file_or_code_extension, is_iana_tld};
use std::hint::black_box;

fn bench_tld_binary_search(c: &mut Criterion) {
    let mut group = c.benchmark_group("tld_binary_search");

    let valid_tlds = [
        "com", "org", "net", "top", "cn", "ai", "io", "dev", "app", "xyz", "tech", "site",
        "online", "club", "vip", "shop", "store", "live", "wiki",
    ];

    let invalid_tlds = [
        "notatld",
        "invalidtld",
        "foobar",
        "testtld",
        "unknown",
        "rs123",
        "jsx",
    ];

    group.bench_function("valid_tld_lookup", |b| {
        b.iter(|| {
            for tld in &valid_tlds {
                black_box(is_iana_tld(black_box(tld)));
            }
        })
    });

    group.bench_function("invalid_tld_lookup", |b| {
        b.iter(|| {
            for tld in &invalid_tlds {
                black_box(is_iana_tld(black_box(tld)));
            }
        })
    });

    group.bench_function("code_extension_lookup", |b| {
        b.iter(|| {
            for ext in &["rs", "js", "ts", "py", "html", "name", "length", "notcode"] {
                black_box(is_file_or_code_extension(black_box(ext)));
            }
        })
    });

    group.finish();
}

fn bench_url_detection(c: &mut Criterion) {
    let mut group = c.benchmark_group("url_detection");

    group.bench_function("validate_https_url", |b| {
        b.iter(|| {
            black_box(is_valid_url(black_box(
                "https://github.com/flyclip-app/flyclip",
            )))
        })
    });

    group.bench_function("validate_bare_domain", |b| {
        b.iter(|| black_box(is_valid_url(black_box("unifan.top"))))
    });

    group.bench_function("validate_custom_scheme", |b| {
        b.iter(|| {
            black_box(is_valid_url(black_box(
                "vscode://vscode.git/clone?url=https://x.com",
            )))
        })
    });

    group.bench_function("disambiguate_code_filename", |b| {
        b.iter(|| black_box(is_valid_url(black_box("main.rs"))))
    });

    group.bench_function("disambiguate_code_property", |b| {
        b.iter(|| black_box(is_valid_url(black_box("user.name"))))
    });

    let prose_with_url = "Please visit unifan.top and https://github.com/flyclip for more details.";
    let prose_with_code = "Let x = user.name; in main.rs and index.html with console.log(data);";

    group.bench_function("extract_urls_from_prose", |b| {
        b.iter(|| black_box(find_urls(black_box(prose_with_url))))
    });

    group.bench_function("extract_urls_from_code_prose", |b| {
        b.iter(|| black_box(find_urls(black_box(prose_with_code))))
    });

    group.bench_function("is_only_url_bare_domain", |b| {
        b.iter(|| black_box(is_only_url(black_box("unifan.top"))))
    });

    group.bench_function("normalize_bare_domain", |b| {
        b.iter(|| black_box(normalize_url(black_box("unifan.top"))))
    });

    group.bench_function("normalize_validated_bare_domain", |b| {
        b.iter(|| black_box(normalize_validated_url(black_box("unifan.top"))))
    });

    group.finish();
}

criterion_group!(benches, bench_tld_binary_search, bench_url_detection);
criterion_main!(benches);
