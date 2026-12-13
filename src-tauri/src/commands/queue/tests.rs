use super::*;

#[test]
fn only_a_fable_caller_adds_cleanup_items() {
    assert!(cleanup_allowed(Some("fable")).is_ok());
    for model in [Some("opus"), Some("sonnet"), Some("haiku"), None] {
        assert!(cleanup_allowed(model).unwrap_err().contains("harness queue add"));
    }
}
