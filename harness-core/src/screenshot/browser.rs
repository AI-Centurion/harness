//! Driving a headless browser with Playwright, from a copy of `playwright-core` in Harness's own folder, so it works for
//! any repository and changes none. The copy drives the Chrome installed on this Mac, so no browser is downloaded.

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use serde_json::Value;

use super::Shot;

/// The version of `playwright-core` installed, which a GitHub runner installs too (claude-worker-shared.yml). It names the
/// copy's folder, so changing it installs the new one.
const VERSION: &str = include_str!("playwright-version.txt").trim_ascii();

/// Loads the page, presses the button and saves the picture.
const TAKE: &str = include_str!("take.js");

/// The programs it runs; tests put stand-ins here.
pub(super) struct Programs<'a> {
    pub node: &'a str,
    pub npm: &'a str,
}

/// Takes `shot` and gives what the page said (`take.js`), installing Playwright under home folder `home` first when it
/// is not there. A step that failed is an error saying what to do about it.
pub(super) fn take(programs: &Programs, home: &Path, shot: &Shot) -> Result<Value, String> {
    let playwright = install(programs, home)?;
    let mut node = Command::new(programs.node);
    // The page's address, the file and the button's text are arguments of their own, never part of the script.
    node.args(["--input-type=commonjs", "-e", TAKE, "--"]).arg(&playwright).arg(shot.url).arg(&shot.file).arg(if shot.phone { "phone" } else { "desktop" }).args(shot.click);
    let out = run(node, &playwright)?;
    let taken: Value = serde_json::from_slice(&out.stdout).map_err(|_| format!("The browser script failed: {}", String::from_utf8_lossy(&out.stderr).trim()))?;
    match taken["failed"].as_str() {
        None => Ok(taken),
        Some(step) => Err(failure(step, taken["error"].as_str().unwrap_or_default(), shot, &playwright)),
    }
}

/// What went wrong at `step` of `take.js`, with its `error`, and what to do next.
fn failure(step: &str, error: &str, shot: &Shot, playwright: &Path) -> String {
    let error = crate::pr::report::strip_colour(error.trim());
    let first = error.lines().next().unwrap_or_default();
    match step {
        "browser" => format!(
            "No headless browser could start. If Google Chrome is not installed, install it, or run `node \"{}\" install chromium-headless-shell`. If one is, run the command again with the Bash sandbox turned off.\n{error}",
            playwright.join("cli.js").display()
        ),
        "load" => format!("{} did not load: {first}\nCheck the address and that its server runs; `harness-command server --wait` starts one and waits until it answers.", shot.url),
        "click" => format!("Could not press a button with the text \"{}\": {error}\nGive --click the text of a button the page shows.", shot.click.unwrap_or_default()),
        "save" => format!("Could not save {}: {first}\nGive a file in a folder you can write to.", shot.file.display()),
        _ => format!("{error} Run the command again; if it stops again, the page or the browser hangs."),
    }
}

/// The folder of Harness's copy of `playwright-core`, installed when it is not there. It is installed beside its place and
/// then moved, so a run that is cut short, or two at once, never leave half a copy.
fn install(programs: &Programs, home: &Path) -> Result<PathBuf, String> {
    let root = crate::harness_folder(home).join("playwright");
    let copy = root.join(VERSION);
    let playwright = copy.join("node_modules/playwright-core");
    let is_installed = || playwright.join("package.json").is_file();
    if is_installed() {
        return Ok(playwright);
    }
    let partial = root.join(format!("{VERSION}-installing-{}", std::process::id()));
    let installed = npm_install(programs.npm, &partial);
    if installed.is_ok() {
        // Fails when another run put its copy there first, which serves as well.
        let _ = std::fs::rename(&partial, &copy);
    }
    let _ = std::fs::remove_dir_all(&partial);
    installed?;
    if is_installed() {
        Ok(playwright)
    } else {
        Err(format!("npm installed playwright-core, but it is not in {}. Delete that folder, then run the command again.", copy.display()))
    }
}

/// Installs `playwright-core` with `npm` in the new folder `folder`.
fn npm_install(npm: &str, folder: &Path) -> Result<(), String> {
    std::fs::create_dir_all(folder).map_err(|e| format!("Could not make {}: {e}. If the Bash sandbox is on, run the command again with it turned off.", folder.display()))?;
    let mut install = Command::new(npm);
    install.args(["install", "--no-audit", "--no-fund", "--ignore-scripts", "--prefix"]).arg(folder).arg(format!("playwright-core@{VERSION}"));
    let out = run(install, folder)?;
    if out.status.success() {
        return Ok(());
    }
    let said = String::from_utf8_lossy(&out.stderr);
    Err(format!("Could not install playwright-core {VERSION} with npm. Check the network, then run the command again; if the Bash sandbox is on, turn it off for that.\n{}", said.trim()))
}

/// Runs `command` in `folder` with no input and gives its output, naming Node when it is not installed.
fn run(mut command: Command, folder: &Path) -> Result<std::process::Output, String> {
    let program = command.get_program().to_string_lossy().into_owned();
    command.current_dir(folder).stdin(Stdio::null()).output().map_err(|e| match e.kind() {
        ErrorKind::NotFound => format!("`{program}` is not installed or not on the PATH, and taking a screenshot needs Node.js. Install it, for example with `brew install node`, then run the command again."),
        _ => format!("Could not run `{program}`: {e}"),
    })
}
