use super::*;

const HOUR: u64 = 60 * 60;

#[test]
fn a_run_github_never_lists_is_over_after_a_while() {
    assert!(!run_is_over(None, 60));
    assert!(run_is_over(None, HOUR));
}

#[test]
fn a_working_item_gets_a_new_run_only_after_the_job_limit() {
    assert!(!gets_new_run(true, HOUR));
    assert!(gets_new_run(true, 6 * HOUR));
    assert!(gets_new_run(false, HOUR));
    assert!(!gets_new_run(false, 60));
}
