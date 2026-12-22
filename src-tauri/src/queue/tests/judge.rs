//! The message a judge gets for a pull request.

use super::*;

#[test]
fn judge_message_refuses_a_description_without_a_passing_deklonk_table_or_a_long_diff() {
    let ready =
        "Why.\n\n| Function | Branches | Coverage | CRAP |\n|-|-|-|-|\n| `f` | 6 | 100% | 6.0 |";
    let pr = |body: &str| json!({"title": "feat: x", "body": body});
    let no_table =
        "The description has no deklonk Before and after table at 100% coverage and CRAP under 10.";
    assert_eq!(judge_message(5, &pr("No table."), "d"), Err(no_table));
    assert_eq!(
        judge_message(5, &json!({"title": "feat: x"}), "d"),
        Err(no_table)
    );
    assert_eq!(
        judge_message(5, &pr(&ready.replace("100%", "90%")), "d"),
        Err(no_table)
    );
    assert_eq!(
        judge_message(5, &pr(ready), &"x".repeat(super::JUDGE_MAX_DIFF + 1)),
        Err("The diff is too long to merge without the user.")
    );
    assert_eq!(
        judge_message(5, &pr(ready), "+a"),
        Ok(format!(
            "Pull request #5: feat: x\n\n## Description\n{ready}\n\n## Diff\n```diff\n+a\n```\n"
        ))
    );
}
