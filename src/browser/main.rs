//! WASI entry point. The browser worker drives the exports on a local filesystem.
#[cfg(target_os = "wasi")]
mod bridge;
#[cfg(target_os = "wasi")]
mod desktop;
#[cfg(target_os = "wasi")]
mod spatial;

fn main() {}
