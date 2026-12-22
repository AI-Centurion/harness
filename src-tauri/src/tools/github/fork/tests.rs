use super::*;

#[test]
fn only_a_fork_whose_parent_or_source_is_harness_is_taken() {
    assert!(forked_from_harness(&format!(
        "{HARNESS_REPO}\n{HARNESS_REPO}\n"
    )));
    assert!(forked_from_harness(&format!(
        "someone/harness\n{HARNESS_REPO}\n"
    )));
    assert!(!forked_from_harness(
        "codeallthethingz/harness-harness\ncodeallthethingz/harness-harness\n"
    ));
    assert!(!forked_from_harness("null\nnull\n"));
}
