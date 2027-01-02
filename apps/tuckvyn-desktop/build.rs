//! Embed the Windows executable icon and version metadata.
//!
//! Other platforms do not need resource compilation: the window icon is
//! loaded from the committed brand PNG at runtime.

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=../../assets/branding/tuckvyn.ico");
    embed_windows_icon();
}

#[cfg(windows)]
fn embed_windows_icon() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let manifest_dir = std::path::PathBuf::from(
        std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR is set by cargo"),
    );
    let icon = manifest_dir.join("../../assets/branding/tuckvyn.ico");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(icon.to_str().expect("icon path is valid UTF-8"));
    resource.set("FileDescription", "Tuckvyn Archive Manager");
    resource.set("ProductName", "Tuckvyn");
    resource.set("OriginalFilename", "tuckvyn-desktop.exe");
    resource.set("LegalCopyright", "Copyright (c) Tuckvyn contributors");
    resource
        .compile()
        .expect("failed to compile Windows resources with winresource");
}

#[cfg(not(windows))]
fn embed_windows_icon() {}
