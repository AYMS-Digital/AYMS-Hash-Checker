//! Embeds the application icon and version information into the Windows
//! executable. On other targets nothing is done.

fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    let mut resource = winresource::WindowsResource::new();
    resource
        .set_icon("assets/icon.ico")
        .set("ProductName", "AYMS Hash Checker")
        .set("FileDescription", "AYMS Hash Checker")
        .set("CompanyName", "AYMS Digital")
        .set("LegalCopyright", "© 2026 AYMS Digital");
    resource
        .compile()
        .expect("failed to embed the Windows resources (icon, version information)");
}
