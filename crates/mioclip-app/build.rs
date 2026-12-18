fn main() {
    println!("cargo:rerun-if-changed=../../assets/mioclip_icon.ico");
    #[cfg(windows)]
    {
        if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("../../assets/mioclip_icon.ico");
            res.compile().expect("embed MioClip Windows icon resource");
        }
    }
}
