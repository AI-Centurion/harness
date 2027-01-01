//! `harness-command screenshot` with shell scripts in place of Node and npm: no browser and no network.

use std::os::unix::fs::PermissionsExt;

use serde_json::json;

use super::browser::take;
use super::*;

fn strings(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn shot() -> Shot<'static> {
    Shot { url: "http://localhost:3000", file: "/work/a.png".into(), phone: true, click: Some("Say \"hi\"; $(rm x)") }
}

#[test]
fn the_flags_may_come_anywhere_and_the_file_is_in_the_callers_folder() {
    let expect = |file: &str, phone, click| Shot { url: "http://localhost:3000", file: file.into(), phone, click };
    let cwd = Path::new("/work");
    assert_eq!(parse(&strings(&["http://localhost:3000", "a.png"]), cwd).unwrap(), expect("/work/a.png", false, None));
    assert_eq!(parse(&strings(&["--phone", "http://localhost:3000", "--click", "--Save", "/tmp/a.JPG"]), cwd).unwrap(), expect("/tmp/a.JPG", true, Some("--Save")));
}

#[test]
fn wrong_arguments_say_what_to_write() {
    let error = |a: &[&str]| parse(&strings(a), Path::new("/work")).unwrap_err();
    for a in [&["http://x"][..], &["http://x", "a.png", "b.png"], &["http://x", "a.png", "--click"], &["http://x", "a.png", "--click", " "], &["http://x", "a.png", "--tablet"]] {
        assert_eq!(error(a), crate::usage("screenshot"), "{a:?}");
    }
    assert!(error(&["index.html", "a.png"]).starts_with("index.html is not an http or https address."));
    assert_eq!(error(&["http://x", "a.pdf"]), "a.pdf is not a picture's name: end it in .png or .jpg.");
}

#[test]
fn the_report_lists_the_console_errors_and_names_an_error_page() {
    let fine = json!({"status": 200, "title": "Home", "consoleErrors": []});
    assert_eq!(report(&shot(), &fine), "Saved /work/a.png\nPage: Home\nNo console errors.");
    let broken = json!({"status": 404, "title": "", "consoleErrors": ["Uncaught Error: x", "no image"]});
    assert_eq!(
        report(&shot(), &broken),
        "Saved /work/a.png\nPage: (no title)\nThe server answered with status 404, so this may be an error page.\nConsole errors (2):\n- Uncaught Error: x\n- no image"
    );
}

/// A home folder for test `name` with a stand-in for Node that saves its arguments after the script to `arguments` and
/// prints `answer`, and one for npm that installs an empty `playwright-core` and counts its runs in `installs`.
struct Stage {
    home: PathBuf,
    node: String,
    npm: String,
}

impl Stage {
    fn new(name: &str, answer: &str) -> Stage {
        let home = std::env::temp_dir().join(format!("harness-screenshot-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&home);
        std::fs::create_dir_all(&home).unwrap();
        let script = |program: &str, text: String| {
            let path = home.join(program);
            std::fs::write(&path, format!("#!/bin/sh\n{text}\n")).unwrap();
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            path.to_str().unwrap().to_string()
        };
        let node = script("node", format!("shift 4\nprintf '%s\\n' \"$@\" > '{}'\ncat <<'END'\n{answer}\nEND", home.join("arguments").display()));
        let npm = script("npm", format!("echo run >> '{}'\nmkdir -p node_modules/playwright-core\necho '{{}}' > node_modules/playwright-core/package.json", home.join("installs").display()));
        Stage { home, node, npm }
    }

    fn take(&self) -> Result<Value, String> {
        take(&Programs { node: &self.node, npm: &self.npm }, &self.home, &shot())
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.home.join(file)).unwrap()
    }
}

impl Drop for Stage {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.home);
    }
}

#[test]
fn playwright_is_installed_once_and_the_page_goes_to_the_script_as_arguments() {
    let stage = Stage::new("installs", r#"{"status":200,"title":"T","consoleErrors":[]}"#);
    assert_eq!(stage.take().unwrap()["title"], "T");
    stage.take().unwrap();
    assert_eq!(stage.read("installs"), "run\n");
    let arguments = stage.read("arguments");
    let (playwright, page) = arguments.split_once('\n').unwrap();
    assert!(playwright.starts_with(crate::harness_folder(&stage.home).join("playwright").to_str().unwrap()), "{playwright}");
    assert_eq!(page, "http://localhost:3000\n/work/a.png\nphone\nSay \"hi\"; $(rm x)\n");
}

#[test]
fn each_failed_step_says_what_to_do_next() {
    for (step, says) in [
        ("browser", "If Google Chrome is not installed, install it, or run `node \""),
        ("load", "http://localhost:3000 did not load: went wrong\nCheck the address"),
        ("click", "with the text \"Say \"hi\"; $(rm x)\": went wrong"),
        ("save", "Could not save /work/a.png: went wrong"),
        ("time", "went wrong Run the command again"),
    ] {
        let stage = Stage::new(step, &format!(r#"{{"failed":"{step}","error":"went wrong"}}"#));
        let error = stage.take().unwrap_err();
        assert!(error.contains(says), "{error}");
    }
}

#[test]
fn a_missing_node_a_failed_install_and_a_broken_script_are_named() {
    let mut stage = Stage::new("missing", "not json");
    assert!(stage.take().unwrap_err().starts_with("The browser script failed"));
    stage.node = "/no/such/node".into();
    assert!(stage.take().unwrap_err().contains("`/no/such/node` is not installed or not on the PATH, and taking a screenshot needs Node.js. Install it, for example with `brew install node`"));
    std::fs::remove_dir_all(crate::harness_folder(&stage.home)).unwrap();
    std::fs::write(&stage.npm, "#!/bin/sh\necho no network >&2\nexit 1\n").unwrap();
    let error = stage.take().unwrap_err();
    assert!(error.starts_with("Could not install playwright-core") && error.ends_with("no network"), "{error}");
    assert_eq!(std::fs::read_dir(crate::harness_folder(&stage.home).join("playwright")).unwrap().count(), 0);
}
