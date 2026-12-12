fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    #[cfg(feature = "desktop")]
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        // GPUI provides the high-DPI application manifest. Only the desktop
        // executable needs our product metadata and the original app icon.
        println!("cargo:rerun-if-changed=assets/icon.ico");
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .set("CompanyName", "Jakub Vysocan")
            .set("ProductName", "100mscript")
            .set("OriginalFilename", "100mscript.exe")
            .set("FileDescription", "100mscript")
            .compile_for("100mscript")
            .expect("Windows resource compiler");
    }
}
