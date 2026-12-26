use super::*;
use crate::agent::RemoteRun;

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

#[test]
fn a_run_another_runner_took_over_from_is_no_failure() {
    let run = RemoteRun { id: "run".into(), ..RemoteRun::default() };
    assert!(was_replaced(&run, next_runner(&run).as_ref()));
    assert!(!was_replaced(&run, Some(&run)));
    assert!(!was_replaced(&run, None));
}

#[test]
fn a_run_gives_up_two_runners_at_most_and_a_later_run_may_again() {
    let first = RemoteRun { id: "run".into(), ..RemoteRun::default() };
    let second = next_runner(&first).unwrap();
    assert_ne!(second.id, first.id);
    let third = next_runner(&second).unwrap();
    assert_eq!(next_runner(&third), None);
    assert_eq!(new_run(third, Path::new("/a")).runners_replaced, 0);
}
