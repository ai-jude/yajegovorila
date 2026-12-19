//! Emits link flags for the prebuilt tinyasr/tinylid static library, selecting
//! the directory by target triple (host builds use `native/`, Android builds use
//! `native/android-<arch>/`).
//!
//! The `native` cargo feature gates the FFI layer. Without it the pure-Rust
//! modules (text, models, audio, state) still build and their unit tests run.

fn main() {
    println!("cargo:rerun-if-changed=native");
    println!("cargo:rerun-if-env-changed=CARGO_FEATURE_NATIVE");

    if std::env::var_os("CARGO_FEATURE_NATIVE").is_none() {
        return;
    }

    let target = std::env::var("TARGET").unwrap_or_default();

    let arch_dir = target
        .contains("aarch64-linux-android")
        .then_some("android-arm64")
        .or_else(|| target.contains("armv7-linux-androideabi").then_some("android-armv7"))
        .or_else(|| target.contains("x86_64-linux-android").then_some("android-x86_64"))
        .or_else(|| target.contains("i686-linux-android").then_some("android-x86"));

    let native = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("native");
    let dir = match arch_dir {
        Some(d) => native.join(d),
        None => native,
    };

    println!("cargo:rustc-link-search=native={}", dir.display());
    println!("cargo:rustc-link-lib=static=tinyasr");

    if target.contains("windows") {
        println!("cargo:rustc-link-lib=bcrypt");
        println!("cargo:rustc-link-lib=ws2_32");
        println!("cargo:rustc-link-lib=userenv");
    }
}
