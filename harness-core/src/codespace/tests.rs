use super::*;

#[test]
fn a_codespace_is_made_on_main_with_the_longest_idle_timeout() {
    let args = create_args("ann/harness-harness", "Harness #12");
    assert_eq!(&args[..8], ["codespace", "create", "--repo", "ann/harness-harness", "--branch", "main", "--display-name", "Harness #12"]);
    assert!(args.windows(2).any(|w| w == ["--idle-timeout", "240m"]));
    assert!(args.contains(&"--default-permissions".to_string()));
}

#[test]
fn a_secret_file_is_written_from_stdin_readable_only_by_its_owner() {
    assert_eq!(put_file_command("link"), "umask 077 && mkdir -p ~/.harness-build && cat > ~/.harness-build/link");
}

#[test]
fn the_server_line_reads_the_token_from_its_file_and_quotes_the_remote_command() {
    let line = ssh_line(Some(Path::new("/tmp/it's")), "cs-1", "cd /w && bash run.sh");
    assert_eq!(line, r#"GH_TOKEN="$(cat '/tmp/it'\''s')" gh codespace ssh --codespace 'cs-1' -- 'cd /w && bash run.sh'"#);
    assert_eq!(ssh_line(None, "cs-1", "x"), "gh codespace ssh --codespace 'cs-1' -- 'x'");
}

#[test]
fn the_clone_is_in_workspaces_under_the_repository_name() {
    assert_eq!(workspace("ann/harness-harness"), "/workspaces/harness-harness");
}

#[test]
fn a_token_file_that_cannot_be_read_says_so_without_its_path() {
    let err = gh(Some(Path::new("/no/such/token"))).unwrap_err();
    assert!(err.starts_with("Could not read the saved GitHub token"));
    assert!(!err.contains("/no/such"));
}
