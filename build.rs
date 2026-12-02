fn main() {
    println!("cargo:rerun-if-changed=src-tauri/icons/icon.ico");
    println!("cargo:rerun-if-changed=src/assets/app-icon.png");

    #[cfg(target_os = "windows")]
    {
        if std::path::Path::new("src-tauri/icons/icon.ico").exists() {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("src-tauri/icons/icon.ico");
            res.set("ProductName", "OpenTermX");
            res.set("FileDescription", "OpenTermX — Native Rust SSH & SFTP Workspace");
            res.set("LegalCopyright", "Copyright © 2026 Angelo Lopez Torrico");
            if let Err(err) = res.compile() {
                println!("cargo:warning=No se pudo incrustar icon.ico en Windows: {err}");
            }
        }
    }
}
