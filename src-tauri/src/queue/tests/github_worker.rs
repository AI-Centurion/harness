//! A worker on a GitHub runner: its rules.

use super::*;

#[test]
fn a_worker_on_github_is_told_its_name() {
    let sections = github_sections("agent-name");
    assert!(sections.contains(&crate::names::rule("agent-name")));
    assert!(sections.contains(&queue_link_rules()));
}
