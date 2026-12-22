pub(crate) mod dictation;
pub(crate) mod files;
pub(crate) mod issues;
pub(crate) mod jira;
pub(crate) mod projects;
pub(crate) mod prs;
pub(crate) mod quality;
pub(crate) mod queue;
pub(crate) mod settings;
pub(crate) mod shared;
pub(crate) mod slack;
pub(crate) mod system;
pub(crate) mod terminals;
pub(crate) mod timers;

#[cfg(test)]
mod tests {
    use std::path::Path;

    /// Commands that stay on the main thread: both place a webview in the main window and must apply in call order
    /// (see the shortcut note above `open_artifact`).
    const MAIN_THREAD: [&str; 2] = ["open_artifact", "place_artifact"];

    /// The names of the commands in `source` that are plain `fn`s with a bare `#[tauri::command]`.
    fn main_thread_commands(source: &str) -> Vec<String> {
        let mut lines = source.lines();
        let mut found = Vec::new();
        while let Some(line) = lines.next() {
            if line.trim() != "#[tauri::command]" {
                continue;
            }
            let Some(signature) = lines.by_ref().find(|l| !l.trim_start().starts_with("#[")) else {
                break;
            };
            if let Some(name) = signature
                .split_once(" fn ")
                .filter(|_| !signature.contains("async fn"))
                .map(|(_, rest)| rest)
            {
                found.push(name.split('(').next().unwrap_or_default().to_string());
            }
        }
        found
    }

    fn sources(dir: &Path) -> Vec<String> {
        std::fs::read_dir(dir)
            .unwrap()
            .flat_map(|entry| {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    return sources(&path);
                }
                let is_test_file = path.file_name().is_some_and(|n| n == "tests.rs");
                let is_rust = path.extension().is_some_and(|e| e == "rs");
                if is_rust && !is_test_file {
                    vec![std::fs::read_to_string(&path).unwrap()]
                } else {
                    vec![]
                }
            })
            .collect()
    }

    /// The names of every command in `source`, however its `#[tauri::command]` is written.
    fn commands(source: &str) -> Vec<String> {
        let mut lines = source.lines();
        let mut found = Vec::new();
        while let Some(line) = lines.next() {
            if !line.trim().starts_with("#[tauri::command") {
                continue;
            }
            let Some(signature) = lines.by_ref().find(|l| !l.trim_start().starts_with("#[")) else {
                break;
            };
            if let Some((_, rest)) = signature.split_once("fn ") {
                found.push(
                    rest.split(['(', '<'])
                        .next()
                        .unwrap_or_default()
                        .to_string(),
                );
            }
        }
        found
    }

    #[test]
    fn finds_every_command() {
        let source = "#[tauri::command]\npub(crate) fn a() {}\n#[tauri::command(async)]\npub(crate) fn b() {}\n\
                      #[tauri::command]\npub(crate) async fn c<R: Runtime>() {}\n#[tauri::command]\n#[allow(unused)]\nfn d(x: u8) {}\n\
                      #[tauri::command]\n";
        assert_eq!(commands(source), ["a", "b", "c", "d"]);
    }

    /// The phone server refuses a command with no label, so a new command without one would not work from a phone.
    #[test]
    fn every_command_has_an_access_label_and_every_label_a_command() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found: Vec<String> = sources(&dir).iter().flat_map(|s| commands(s)).collect();
        found.sort();
        let unlabelled: Vec<_> = found
            .iter()
            .filter(|c| crate::access::label(c).is_none())
            .collect();
        assert!(
            unlabelled.is_empty(),
            "give these commands a label in access.rs `LABELS`: {unlabelled:?}"
        );
        let stale: Vec<_> = crate::access::LABELS
            .iter()
            .map(|(n, _)| n)
            .filter(|n| found.binary_search(&n.to_string()).is_err())
            .collect();
        assert!(
            stale.is_empty(),
            "these labels in access.rs `LABELS` name no command: {stale:?}"
        );
    }

    #[test]
    fn finds_only_bare_commands_on_plain_fns() {
        let source = "#[tauri::command]\npub(crate) fn a() {}\n#[tauri::command(async)]\npub(crate) fn b() {}\n\
                      #[tauri::command]\npub(crate) async fn c() {}\n#[tauri::command]\n#[allow(unused)]\npub(crate) fn d(x: u8) {}\n\
                      #[tauri::command]\n";
        assert_eq!(main_thread_commands(source), ["a", "d"]);
    }

    #[test]
    fn only_the_listed_commands_run_on_the_main_thread() {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/commands");
        let mut found: Vec<String> = sources(&dir)
            .iter()
            .flat_map(|s| main_thread_commands(s))
            .collect();
        found.sort();
        assert_eq!(
            found, MAIN_THREAD,
            "a plain `fn` command runs on the main thread; use `#[tauri::command(async)]`"
        );
    }
}
