use std::path::PathBuf;
use std::process::Command;

fn main() {
    build_harness_command();
    tauri_build::build()
}

/// Builds harness-command for this build's target and profile and copies it to where tauri.conf.json `externalBin`
/// looks, `binaries/harness-command-<target>`; the bundle then has it next to `harness`, and `cargo tauri dev` copies it
/// next to the dev binary. It builds in a target folder of its own, `harness-command` in the workspace's (`target`, or
/// `CARGO_TARGET_DIR` when set): this build holds the lock on the workspace's.
fn build_harness_command() {
    let env = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("{name} is not set"));
    let manifest = PathBuf::from(env("CARGO_MANIFEST_DIR"));
    let root = manifest
        .parent()
        .expect("src-tauri is in the workspace folder");
    let (target, release) = (env("TARGET"), env("PROFILE") == "release");
    // A relative CARGO_TARGET_DIR is taken from the workspace folder, where this app is built.
    let workspace_target =
        std::env::var_os("CARGO_TARGET_DIR").map_or_else(|| root.join("target"), |d| root.join(d));
    let target_dir = workspace_target.join("harness-command");
    let mut cargo = Command::new(env("CARGO"));
    cargo
        .current_dir(root)
        .args([
            "build",
            "--locked",
            "-p",
            "harness-command",
            "--target",
            &target,
            "--target-dir",
        ])
        .arg(&target_dir);
    if release {
        cargo.arg("--release");
    }
    let status = cargo
        .status()
        .expect("could not run cargo to build harness-command");
    assert!(status.success(), "harness-command did not build");
    let built = target_dir
        .join(&target)
        .join(if release { "release" } else { "debug" })
        .join("harness-command");
    let binaries = manifest.join("binaries");
    std::fs::create_dir_all(&binaries).expect("could not make src-tauri/binaries");
    std::fs::copy(&built, binaries.join(format!("harness-command-{target}")))
        .expect("could not copy harness-command");
    println!("cargo:rerun-if-changed=../harness-core");
    println!("cargo:rerun-if-changed=../harness-command");
    println!("cargo:rerun-if-changed=../Cargo.lock");
    println!("cargo:rerun-if-env-changed=CARGO_TARGET_DIR");
}
