#[path = "blood/windows.rs"]
mod windows;
fn main() {
    windows::driver();
    println!("cargo:rerun-if-changed=blood");
    println!("cargo:rerun-if-changed=workspace.blood");
    for key in ["BLOOD", "LLVM_BIN", "BLOOD_CPU", "BLOOD_CC", "PYTHON"] {
        println!("cargo:rerun-if-env-changed={key}");
    }
    let dir = std::env::var("OUT_DIR").unwrap();
    let target = std::env::var("TARGET").unwrap();
    let python = std::env::var("PYTHON")
        .unwrap_or_else(|_| if cfg!(windows) { "python" } else { "python3" }.to_owned());
    let status = std::process::Command::new(python)
        .env("MEASURE_BUILD_SCRIPT", std::env::current_exe().unwrap())
        .env("PYTHONUTF8", "1")
        .args(["blood/build.py", &dir, &target])
        .status()
        .expect("Launch the Blood build");
    assert!(status.success(), "Blood compiler failed");
    println!("cargo:rustc-link-search=native={dir}");
    println!("cargo:rustc-link-lib=static=measurement");
    if target.contains("windows") {
        println!("cargo:rustc-link-lib=synchronization");
    }
    if target.ends_with("windows-msvc") {
        // Blood emits direct calls to printf and snprintf. In the UCRT their
        // normal definitions are inline in stdio.h, outside the COFF inputs.
        println!("cargo:rustc-link-lib=legacy_stdio_definitions");
    }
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
