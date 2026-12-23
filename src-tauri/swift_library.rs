//! Links the app with the Swift code in swift/: compiled here on a Mac, or taken from mac-built/ when building on Linux.

use std::path::{Path, PathBuf};
use std::process::Command;

/// The oldest macOS the Swift code runs on: the first whose own Swift libraries have everything it links to.
/// `minimumSystemVersion` in tauri.conf.json says the same.
const SWIFT_MACOS: &str = "13.0";

/// The library's name, in `lib<name>.a`.
const LIBRARY: &str = "harness_swift";

/// Set to make a Mac link mac-built/'s library too, as Linux does (scripts/mac-release/remake-mac-built.sh).
const LINK_MAC_BUILT: &str = "HARNESS_LINK_MAC_BUILT";

pub fn link() {
    println!("cargo:rerun-if-changed=swift");
    println!("cargo:rerun-if-changed=mac-built");
    println!("cargo:rerun-if-env-changed={LINK_MAC_BUILT}");
    if cfg!(target_os = "macos") {
        let toolchain_libraries = toolchain().join("lib/swift/macosx");
        println!("cargo:rustc-link-search=native=/usr/lib/swift");
        println!("cargo:rustc-link-search=native={}", toolchain_libraries.display());
    }
    if cfg!(target_os = "macos") && std::env::var_os(LINK_MAC_BUILT).is_none() {
        link_library_in(&compile());
    } else {
        link_library_in(Path::new(&env("CARGO_MANIFEST_DIR")).join("mac-built").as_path());
    }
    if !cfg!(target_os = "macos") {
        link_apple_libraries_of_the_stubs();
    }
    // Rust links for a macOS older than Swift's concurrency library was part of, so the linker records that library
    // as `@rpath/libswift_Concurrency.dylib`; this is where macOS keeps it.
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}

fn link_library_in(folder: &Path) {
    println!("cargo:rustc-link-search=native={}", folder.display());
    println!("cargo:rustc-link-lib=static={LIBRARY}");
}

fn env(name: &str) -> String {
    std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"))
}

/// Compiles every file in swift/ into one static library; returns its folder.
fn compile() -> PathBuf {
    let out = PathBuf::from(env("OUT_DIR"));
    let arch = match env("CARGO_CFG_TARGET_ARCH").as_str() {
        "aarch64" => "arm64".to_string(),
        other => other.to_string(),
    };
    let status = Command::new("sh")
        .arg("../scripts/mac-release/compile-swift.sh")
        .arg(out.join(format!("lib{LIBRARY}.a")))
        .arg(format!("{arch}-apple-macos{SWIFT_MACOS}"))
        .status()
        .expect("could not run swiftc; it comes with Xcode or its command line tools");
    assert!(status.success(), "swift/ did not build; it needs the macOS 26 SDK (Xcode 26) or newer");
    out
}

fn toolchain() -> PathBuf {
    let swiftc = Command::new("xcrun").args(["--find", "swiftc"]).output().expect("could not run xcrun");
    let swiftc = PathBuf::from(String::from_utf8_lossy(&swiftc.stdout).trim());
    swiftc.parent().and_then(Path::parent).expect("swiftc is in a toolchain's bin folder").to_path_buf()
}

/// The Swift library names the Apple libraries it needs in a way only Apple's linker reads, so Linux's linker is told
/// every library mac-built/stubs/ describes.
fn link_apple_libraries_of_the_stubs() {
    let stubs = Path::new(&env("CARGO_MANIFEST_DIR")).join("mac-built/stubs");
    let names = |folder: &str, suffix: &str| -> Vec<String> {
        let entries = std::fs::read_dir(stubs.join(folder)).unwrap_or_else(|e| panic!("mac-built/stubs/{folder}: {e}"));
        let mut names: Vec<String> = entries
            .filter_map(|entry| entry.ok()?.file_name().to_str()?.strip_suffix(suffix).map(str::to_string))
            .collect();
        names.sort();
        names
    };
    for framework in names("frameworks", ".framework") {
        println!("cargo:rustc-link-lib=framework={framework}");
    }
    for library in names("lib", ".tbd") {
        println!("cargo:rustc-link-lib=dylib={}", library.trim_start_matches("lib"));
    }
}
