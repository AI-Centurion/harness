use super::*;

/// A fresh folder in the temp folder.
fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "harness-issue-images-test-{name}-{}",
        uuid::Uuid::new_v4()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The files on BRANCH of the bare repository at `remote`.
fn files_on_branch(remote: &Path) -> Vec<String> {
    let out = git::run("git", remote, &["ls-tree", "--name-only", BRANCH]).unwrap();
    out.lines().map(String::from).collect()
}

#[test]
fn each_image_is_named_by_the_stamp_its_number_and_its_extension() {
    let images = [PathBuf::from("/a/x.png"), PathBuf::from("/b/y.jpg")];
    assert_eq!(names("17", &images), ["17-1.png", "17-2.jpg"]);
}

#[test]
fn the_markdown_links_each_image_by_its_raw_url_on_the_forks_branch() {
    let names = ["17-1.png".to_string(), "17-2.jpg".to_string()];
    assert_eq!(
        markdown("me/harness", &names),
        "![screenshot 1](https://raw.githubusercontent.com/me/harness/issue-images/17-1.png)\n\
         ![screenshot 2](https://raw.githubusercontent.com/me/harness/issue-images/17-2.jpg)"
    );
}

#[test]
fn a_push_makes_the_branch_then_a_later_one_keeps_the_images_already_there() {
    let remote = scratch("remote");
    git::run("git", &remote, &["init", "-q", "--bare"]).unwrap();
    let url = remote.to_string_lossy().into_owned();
    let source = scratch("source");
    let image = source.join("shot.png");
    std::fs::write(&image, b"\x89PNG\r\n\x1a\n").unwrap();

    assert_eq!(
        push(&scratch("first"), &url, &[image.clone()], "1").unwrap(),
        ["1-1.png"]
    );
    assert_eq!(
        push(&scratch("second"), &url, &[image], "2").unwrap(),
        ["2-1.png"]
    );
    assert_eq!(files_on_branch(&remote), ["1-1.png", "2-1.png"]);
}

#[test]
fn a_push_that_fails_says_so() {
    let image = scratch("missing").join("gone.png");
    let err = push(&scratch("fail"), "/nowhere/at/all", &[image], "1").unwrap_err();
    assert!(!err.is_empty());
}
