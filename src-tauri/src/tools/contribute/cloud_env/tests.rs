use super::*;

#[test]
fn every_offered_environment_has_a_backend_and_nothing_else_does() {
    for name in ENVIRONMENTS {
        assert!(backend(name).is_ok(), "{name}");
    }
    let err = backend("mac").err().unwrap();
    assert!(err.contains("codespaces, claude"), "{err}");
}

#[test]
fn each_backend_names_its_environment() {
    assert_eq!(backend("codespaces").unwrap().label(), "the GitHub Codespace");
    assert_eq!(backend("claude").unwrap().label(), "the Claude Code cloud session");
}
