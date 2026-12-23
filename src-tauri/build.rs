use std::path::PathBuf;
use std::process::Command;

fn main() {
    build_harness_command();
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos") {
        build_dictation();
    }
    tauri_build::build()
}

/// The oldest macOS the Swift code runs on: the first whose own Swift libraries have everything it links to.
/// `minimumSystemVersion` in tauri.conf.json says the same.
const SWIFT_MACOS: &str = "13.0";

/// Compiles swift/Dictation.swift into a library that is linked into the app (dictation.rs calls it). The Swift
/// libraries it needs are part of macOS; the linker finds their names in the SDK and beside the compiler.
fn build_dictation() {
    // Trial: a library built on a Mac beforehand, where there is no swiftc to build it.
    if let Ok(folder) = std::env::var("HARNESS_DICTATION_FOLDER") {
        println!("cargo:rustc-link-search=native={folder}");
        println!("cargo:rustc-link-lib=static=harness_dictation");
        return;
    }
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let out = PathBuf::from(env("OUT_DIR"));
    let arch = match env("CARGO_CFG_TARGET_ARCH").as_str() {
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    };
    let status = Command::new("xcrun")
        .args(["swiftc", "-parse-as-library", "-emit-library", "-static", "-O", "-swift-version", "5"])
        .args(["-module-name", "HarnessDictation", "-target", &format!("{arch}-apple-macos{SWIFT_MACOS}")])
        .arg("swift/Dictation.swift")
        .arg("-o")
        .arg(out.join("libharness_dictation.a"))
        .status()
        .expect("could not run swiftc to build dictation; it comes with Xcode or its command line tools");
    assert!(status.success(), "swift/Dictation.swift did not build; it needs the macOS 26 SDK (Xcode 26) or newer");
    let swiftc = Command::new("xcrun").args(["--find", "swiftc"]).output().expect("could not run xcrun");
    let swiftc = PathBuf::from(String::from_utf8_lossy(&swiftc.stdout).trim());
    let toolchain = swiftc.parent().and_then(|bin| bin.parent()).expect("swiftc is in a toolchain's bin folder");
    println!("cargo:rustc-link-search=native={}", out.display());
    println!("cargo:rustc-link-lib=static=harness_dictation");
    println!("cargo:rustc-link-search=native=/usr/lib/swift");
    println!("cargo:rustc-link-search=native={}", toolchain.join("lib/swift/macosx").display());
    // Rust links for a macOS older than Swift's concurrency library was part of, so the linker records that library
    // as `@rpath/libswift_Concurrency.dylib`; this is where macOS keeps it.
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
    println!("cargo:rerun-if-changed=swift");
}

/// Builds harness-command for this build's target and profile and copies it to where tauri.conf.json `externalBin`
/// looks, `binaries/harness-command-<target>`; the bundle then has it next to `harness`, and `cargo tauri dev` copies it
/// next to the dev binary. It builds in a target folder of its own, `harness-command` in the workspace's (`target`, or
/// `CARGO_TARGET_DIR` when set): this build holds the lock on the workspace's.
fn build_harness_command() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let manifest = PathBuf::from(env("CARGO_MANIFEST_DIR"));
    let root = manifest.parent().expect("src-tauri is in the workspace folder");
    let (target, release) = (env("TARGET"), env("PROFILE") == "release");
    // A relative CARGO_TARGET_DIR is taken from the workspace folder, where this app is built.
    let workspace_target = std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |d| root.join(d));
    let target_dir = workspace_target.join("harness-command");
    let mut cargo = Command::new(env("CARGO"));
    cargo.current_dir(root).args(["build", "--locked", "-p", "harness-command", "--target", &target, "--target-dir"]).arg(&target_dir);
    if release {
        cargo.arg("--release");
    }
    let status = cargo.status().expect("could not run cargo to build harness-command");
    assert!(status.success(), "harness-command did not build");
    let built = target_dir.join(&target).join(if release { "release" } else { "debug" }).join("harness-command");
    let binaries = manifest.join("binaries");
    std::fs::create_dir_all(&binaries).expect("could not make src-tauri/binaries");
    std::fs::copy(&built, binaries.join(format!("harness-command-{target}"))).expect("could not copy harness-command");
    println!("cargo:rerun-if-changed=../harness-core");
    println!("cargo:rerun-if-changed=../harness-command");
    println!("cargo:rerun-if-changed=../Cargo.lock");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
}
