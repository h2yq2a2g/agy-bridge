fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    #[cfg(windows)]
    {
        if std::path::Path::new("assets/icon.ico").is_file() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "agy-bridge");
            res.set("FileDescription", "Antigravity Gemini Control Plane & Local Proxy Bridge");
            if let Err(err) = res.compile() {
                println!("cargo:warning=failed to embed Windows icon resource: {err}");
            }
        }
    }
}
