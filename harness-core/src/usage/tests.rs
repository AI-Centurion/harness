use super::*;

mod hook_settings;
mod hooks;
mod limits;
mod session_files;
mod tokens;

fn record(id: &str, cwd: &str, branch: &str, output: u64) -> String {
    json!({"type": "assistant", "cwd": cwd, "gitBranch": branch, "requestId": "r", "message": {"id": id, "usage": {"output_tokens": output}}}).to_string() + "\n"
}

/// A fresh folder for one `harness` run, as the app's data folder: `usage` is the folder Claude Code passes, and
/// `harness.db` the app's database next to it; the rest is the session's.
fn case(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("harness-usage-run-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(folder.join("usage")).unwrap();
    crate::db::open(folder.join("harness.db")).unwrap();
    folder
}

/// The database of `case`'s folder `folder`.
fn db_of(folder: &Path) -> Connection {
    crate::db::open(folder.join("harness.db")).unwrap()
}

/// A window `percent` used that resets at `resets`.
fn window(percent: f64, resets: u64) -> Window {
    Window {
        percent: Some(percent),
        resets: Some(resets),
    }
}

/// Runs `harness <what> <folder>/usage` as Claude Code does, in another process (`run` reads its standard input):
/// this test binary again, in `folder`, with `stdin` as its input, `account` as `HARNESS_ACCOUNT`, and `HOME` and
/// `CLAUDE_CONFIG_DIR` inside `folder`. Returns its exit code.
fn harness(folder: &Path, what: &str, account: Option<&str>, stdin: &[u8]) -> i32 {
    harness_as(folder, what, account, None, stdin)
}

/// `harness`, with `kind` as the session's account kind (`accounts::KIND_VAR`).
fn harness_as(
    folder: &Path,
    what: &str,
    account: Option<&str>,
    kind: Option<&str>,
    stdin: &[u8],
) -> i32 {
    let mut c = Command::new(std::env::current_exe().unwrap());
    c.args([
        "usage::tests::run_in_child",
        "--exact",
        "--ignored",
        "--nocapture",
        "--quiet",
    ])
    .current_dir(folder)
    .env("HARNESS_TEST_RUN", what)
    .env("HARNESS_TEST_DIR", folder.join("usage"))
    .env("HOME", folder.join("home"))
    .env("CLAUDE_CONFIG_DIR", folder.join("config"))
    .env_remove("HARNESS_ACCOUNT")
    .env_remove(crate::accounts::KIND_VAR)
    .stdin(Stdio::piped())
    .stdout(Stdio::null());
    if let Some(a) = account {
        c.env("HARNESS_ACCOUNT", a);
    }
    if let Some(k) = kind {
        c.env(crate::accounts::KIND_VAR, k);
    }
    let mut child = c.spawn().unwrap();
    child.stdin.take().unwrap().write_all(stdin).unwrap();
    child.wait().unwrap().code().unwrap()
}

/// The other side of `harness`: does nothing in a plain test run. A hook goes through `dispatch`, as in both
/// binaries; a name that is no hook goes to `run` directly, which `dispatch` never does.
#[test]
#[ignore = "run by `harness` in a child process"]
fn run_in_child() {
    let (Ok(what), Ok(dir)) = (
        std::env::var("HARNESS_TEST_RUN"),
        std::env::var("HARNESS_TEST_DIR"),
    ) else {
        return;
    };
    let code = crate::dispatch(&[what.clone(), dir.clone()])
        .unwrap_or_else(|| run(&what, Path::new(&dir)));
    std::process::exit(code);
}

fn read(path: PathBuf) -> Option<String> {
    std::fs::read_to_string(path).ok()
}
