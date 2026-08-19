use std::path::Path;

fn main() {
    #[cfg(target_os = "windows")]
    {
        let manifest_dir = env!("CARGO_MANIFEST_DIR");
        let icon_path = Path::new(manifest_dir).join("../../assets/flyclip_icon.ico");

        let mut res = winresource::WindowsResource::new();
        if icon_path.exists()
            && let Some(icon_str) = icon_path.to_str()
        {
            res.set_icon(icon_str);
        }
        res.set("ProductName", "FlyClip");
        res.set(
            "FileDescription",
            "FlyClip - Fast Text Action Bar for Windows",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 FlyClip Contributors");
        if let Err(e) = res.compile() {
            eprintln!("cargo:warning=Failed to compile Windows resources: {}", e);
        }
    }
}
