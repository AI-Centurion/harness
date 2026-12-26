//! `harness-command publish-images` against a bare repository in place of GitHub, with a stand-in for `gh`.

use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use super::*;

/// A folder for test `name` with the bare repository `github.git`, two pictures, and a `gh` that names it `o/r`.
struct Stage {
    root: PathBuf,
    path: String,
}

impl Stage {
    fn new(name: &str) -> Stage {
        let root = std::env::temp_dir().join(format!("harness-publish-images-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("bin")).unwrap();
        std::fs::write(root.join("bin/gh"), "#!/bin/sh\necho o/r\n").unwrap();
        std::fs::set_permissions(root.join("bin/gh"), std::fs::Permissions::from_mode(0o755)).unwrap();
        // GitHub's address leads to the bare repository.
        let github = root.join("github.git");
        std::fs::write(root.join("gitconfig"), format!("[url \"{}\"]\n\tinsteadOf = https://github.com/o/r.git\n", github.display())).unwrap();
        std::fs::write(root.join("before.png"), "one").unwrap();
        std::fs::write(root.join("a phone.png"), "two").unwrap();
        let path = format!("{}:{}", root.join("bin").display(), std::env::var("PATH").unwrap());
        let stage = Stage { root, path };
        stage.git(&["init", "-q", "--bare", "github.git"]);
        stage
    }

    fn git(&self, args: &[&str]) -> String {
        let out = Command::new("git").args(args).current_dir(&self.root).output().unwrap();
        assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn publish(&self, files: &[&str]) -> Result<String, String> {
        let config = self.root.join("gitconfig");
        let files: Vec<String> = files.iter().map(|f| f.to_string()).collect();
        publish(&self.root, &files, &[("PATH", &self.path), ("GIT_CONFIG_GLOBAL", config.to_str().unwrap())])
    }

    /// The names of the pictures on the branch.
    fn published(&self) -> Vec<String> {
        self.git(&["-C", "github.git", "ls-tree", "--name-only", "pr-images"]).lines().map(String::from).collect()
    }
}

#[test]
fn the_markdown_links_each_picture_on_the_branch_and_earlier_ones_stay() {
    let stage = Stage::new("links");
    let markdown = stage.publish(&["before.png", "a phone.png"]).unwrap();
    let names = stage.published();
    assert_eq!(names.len(), 2);
    assert!(names[0].ends_with("-1-before.png") && names[1].ends_with("-2-a-phone.png"), "{names:?}");
    let link = |alt: &str, name: &str| format!("![{alt}](https://github.com/o/r/blob/pr-images/{name}?raw=true)");
    assert_eq!(markdown, format!("{}\n{}", link("before", &names[0]), link("a-phone", &names[1])));
    stage.publish(&["before.png"]).unwrap();
    assert_eq!(stage.published().len(), 3);
    assert!(stage.git(&["-C", "github.git", "log", "-1", "--format=%s", "pr-images"]).contains("[skip ci]"));
}

#[test]
fn a_push_that_another_worker_beat_is_tried_again() {
    let stage = Stage::new("race");
    // Refuses the first push, as GitHub does one that is not on top of the branch.
    let hook = stage.root.join("github.git/hooks/pre-receive");
    std::fs::write(&hook, "#!/bin/sh\n[ -f refused ] || { touch refused; exit 1; }\n").unwrap();
    std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    stage.publish(&["before.png"]).unwrap();
    assert_eq!(stage.published().len(), 1);
}

#[test]
fn what_is_no_picture_is_refused_before_anything_is_pushed() {
    let stage = Stage::new("refused");
    std::fs::write(stage.root.join("notes.txt"), "x").unwrap();
    assert_eq!(stage.publish(&["gone.png"]).unwrap_err(), "gone.png is not a file.");
    assert!(stage.publish(&["before.png", "notes.txt"]).unwrap_err().starts_with("notes.txt is not a picture's name"));
    assert_eq!(publish_images_cli(&[]).unwrap_err(), crate::usage("publish-images"));
    assert_eq!(stage.git(&["-C", "github.git", "for-each-ref"]), "");
}

#[test]
fn the_command_publishes_from_this_folder_and_refuses_a_missing_file_first() {
    let missing = std::env::temp_dir().join(format!("harness-publish-images-missing-{}.png", std::process::id()));
    let missing = missing.to_str().unwrap().to_string();
    assert_eq!(publish_images_cli(std::slice::from_ref(&missing)).unwrap_err(), format!("{missing} is not a file."));
}
