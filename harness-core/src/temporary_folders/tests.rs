use super::*;

/// A home folder for test `name` with the temporary folders `agents`, each holding a file `notes`.
fn home(name: &str, agents: &[&str]) -> PathBuf {
    let home = std::env::temp_dir().join(format!("harness-temporary-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    for agent in agents {
        std::fs::create_dir_all(root(&home).join(agent)).unwrap();
        std::fs::write(root(&home).join(agent).join("notes"), "x").unwrap();
    }
    home
}

fn left(home: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(root(home)).unwrap().flatten().map(|e| e.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

#[test]
fn a_night_lasts_from_three_to_three() {
    let at = |s: &str| night(s.parse().unwrap());
    assert_eq!(at("2026-12-25T02:59:59"), "2026-12-24");
    assert_eq!(at("2026-12-25T03:00:00"), "2026-12-25");
    assert_eq!(at("2026-12-26T02:00:00"), "2026-12-25");
}

#[test]
fn folders_of_agents_that_are_done_go_and_those_of_the_others_and_in_use_stay() {
    let home = home("clean", &["odd-yak", "calm-lynx", "busy-bee"]);
    std::fs::write(root(&home).join("stray"), "x").unwrap();
    let _open = std::fs::File::open(root(&home).join("busy-bee/notes")).unwrap();
    assert_eq!(clean(&home, &HashSet::from(["odd-yak".to_string()])), Vec::<String>::new());
    assert_eq!(left(&home), ["busy-bee", "odd-yak"]);
}

#[test]
fn a_link_goes_and_what_it_leads_to_stays() {
    let home = home("link", &["odd-yak"]);
    let kept = home.join("kept");
    std::fs::create_dir_all(&kept).unwrap();
    std::os::unix::fs::symlink(&kept, root(&home).join("link")).unwrap();
    assert!(clean(&home, &HashSet::new()).is_empty());
    assert!(left(&home).is_empty() && kept.exists());
}

#[test]
fn without_the_folder_there_is_nothing_to_clean() {
    assert!(clean(Path::new("/nowhere"), &HashSet::new()).is_empty());
}
