//! Reading a worker's report, and sending back a done report with uncommitted files.

use super::*;

#[test]
fn a_change_goes_on_the_same_pull_request() {
    let same = super::change_brief(7, "Title", "feat-a", "Fix the label");
    assert!(
        same.contains("git push origin HEAD:feat-a")
            && same.contains("gh pr edit 7")
            && same.contains("Open no new pull request")
    );
    assert!(!same.contains("gh pr create"));
}

#[test]
fn reads_the_pull_request_number_from_a_done_report() {
    assert_eq!(report_prs("done\n#273\nChecked with cargo test."), [273]);
    assert_eq!(report_prs("done\nOpened #41, then #42."), [41, 42]);
    assert!(
        report_prs("done\nNo number here, # 5, [#207](https://harness.invalid/queue/207)")
            .is_empty()
    );
}

#[test]
fn a_pull_request_is_deklonk_work_when_its_table_is_all_green() {
    let table = |rows: &str| {
        format!("Intro.\n\n## Before and after\n| Function | Branches | Coverage | CRAP |\n|---|---|---|---|\n| `f` (before) | 14 | 0% | 210.0 |\n{rows}\n## Next\n")
    };
    assert!(deklonk_ready(&table(
        "| `f` | 6 | 100% | 6.0 |\n| `g` | 9 | 100% | 9.0 |"
    )));
    assert!(!deklonk_ready(&table(
        "| `f` | 6 | 100% | 6.0 |\n| `g` | 9 | 99% | 9.0 |"
    )));
    assert!(!deklonk_ready(&table("| `f` | 10 | 100% | 10.0 |")));
    assert!(!deklonk_ready(&table("")), "only a before row");
    assert!(!deklonk_ready(
        "A pull request with no table.\n| a | b |\n|---|---|\n| 1 | 2 |"
    ));
    // Columns found by name, in any order, with others between; arrows and before/after columns give the after value.
    assert!(deklonk_ready("| crap | Mutation | function | coverage | branches |\n|-|-|-|-|-|\n| 12 → 6 | 5/5 | `f` | 0% -> 100% | 6 |"));
    assert!(!deklonk_ready(
        "| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% → 80% | 6 |"
    ));
    assert!(deklonk_ready("| Function | Branches | Coverage before | Coverage after | CRAP before | CRAP after |\n|-|-|-|-|-|-|\n| `f` | 6 | 0% | 100% | 42 | 6 |"));
    assert!(!deklonk_ready("| Function | Branches | Coverage before | Coverage after | CRAP before | CRAP after |\n|-|-|-|-|-|-|\n| `f` | 6 | 100% | 100% | 6 | 12 |"));
}

#[test]
fn reads_the_pull_request_repository_from_a_link_in_the_report() {
    let report = "done\n#297\n- See [PR #12](https://github.com/A/b/pull/12) and [PR #297](https://github.com/AdeptMind/ai-agents/pull/297).";
    assert_eq!(
        report_repo(report, 297).as_deref(),
        Some("AdeptMind/ai-agents")
    );
    assert_eq!(report_repo(report, 29), None);
    assert_eq!(report_repo("done\n#297", 297), None);
}

#[test]
fn a_done_report_goes_back_from_a_tree_with_uncommitted_files_or_with_results_to_come_from_github()
{
    let dir = std::env::temp_dir();
    let tree = Some(dir.to_str().unwrap());
    let (dirty, clean): (&dyn Fn(&Path) -> bool, &dyn Fn(&Path) -> bool) = (&|_| true, &|_| false);
    let refusal = |awaits_github, tree, dirty| {
        done_refusal(awaits_github, tree, dirty, Path::new("/reports/1.md"))
    };
    let uncommitted = refusal(false, tree, dirty).unwrap();
    assert!(
        uncommitted.contains(tree.unwrap()) && uncommitted.contains("/reports/1.md"),
        "{uncommitted}"
    );
    let unfinished = refusal(true, tree, clean).unwrap();
    assert!(
        unfinished.contains("run-on-github") && unfinished.contains("/reports/1.md"),
        "{unfinished}"
    );
    assert_eq!(
        refusal(true, tree, dirty),
        Some(uncommitted),
        "uncommitted files are to be dealt with first"
    );
    assert_eq!(refusal(false, tree, clean), None);
    assert_eq!(refusal(false, None, dirty), None);
    assert_eq!(refusal(false, Some("/nowhere/wt-1-odd-yak"), dirty), None);
}
