//! Emits link flags for the prebuilt tinyasr/tinylid static library.
//!
//! The `native` cargo feature gates the FFI layer. Without it the pure-Rust
//! modules (text, models, audio, state) still build and their unit tests run,
//! so `cargo test` works on any machine without tinyasr present.

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_NATIVE");

    if std::env::var_os("CARGO_FEATURE_NATIVE").is_none() {
        return;
    }

    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("native");
    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=tinyasr");

    // Rust's std on Windows requires a few system libraries when linking a
    // static library produced by the MSVC toolchain.
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rustc-link-lib=bcrypt");
        println!("cargo:rustc-link-lib=ws2_32");
        println!("cargo:rustc-link-lib=userenv");
    }
}
