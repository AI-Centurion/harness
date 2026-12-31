//! The worker's prompt and command line.

use super::*;

/// The first message of `item`'s worker, starting with `tmux::HORSE` because Harness writes it: its number, whether it
/// resumes an earlier worker's tree, the open pull request on `branch` it works on and what that needs (failed checks, missing screenshots),
/// then `brief`, the item's own text and its images. Its folder, branch and report file come from `harness-command
/// worktree` (harness-core cli.rs `worker_worktree`).
pub(super) fn worker_prompt(item: &QueueItem, branch: &str, resumed: bool, brief: &str) -> String {
    let mut prompt = format!("{}Item number: {}\n", tmux::HORSE, item.id);
    if resumed {
        prompt.push_str("\nAn earlier worker on this item left the working tree; continue its work there.\n");
    }
    // Here, not only in the brief: a triager's rewrite can drop it, and a pull request into the branch is squash-merged,
    // which loses a merge of the base branch and brings its conflicts back.
    if let (Some("checks" | "conflict" | "change"), Some(n)) = (item.kind.as_deref(), item.pr_number) {
        prompt.push_str(&format!("\nThis item works on open pull request #{n}. Commit on top of `origin/{branch}` and push with `git push origin HEAD:{branch}`. Make no other branch and open no new pull request; report `done` with #{n}.\n"));
    }
    // A queued item has an error only when a bundle's worker left it out of its pull request (bundles.rs).
    if let Some(why) = item.error.as_deref().filter(|_| item.state == "queued") {
        prompt.push_str(&format!("\nThis ticket was nested under another, whose worker left it out of its pull request: {why}\n"));
    }
    if let Some(failure) = &item.pr_failure {
        prompt.push_str(&format!("\nThis item's pull request is open, and needs this since the last worker stopped. {failure}\nThen report `done` with the number again.\n"));
    }
    prompt.push_str(&format!(
        "\nThe brief:\n\nDescription: {}\n\n{}\n\nThe item as the user wrote it:\n\n{}\n",
        item.description.as_deref().unwrap_or_default(),
        brief.trim(),
        item.text.trim()
    ));
    prompt + &image_list(&item.images)
}

/// The end of a first message that comes with `images`: a line per image, after a blank one; empty without images.
pub(super) fn image_list(images: &[String]) -> String {
    if images.is_empty() {
        return String::new();
    }
    let lines: String = images.iter().map(|i| format!("- {i}\n")).collect();
    format!("\nImages that come with it; Read each one:\n{lines}")
}

/// What follows `claude`'s own arguments in a worker's command: `--add-dir` with `worktree` and the other trees of `prs`.
pub(super) fn command_tail(worktree: &str, prs: &[db::MergedPr]) -> String {
    // `--add-dir` takes every word after it, so it comes last.
    let mut tail = format!(" --add-dir {}", tmux::shell_quote(worktree));
    for w in prs.iter().filter_map(|pr| pr.worktree.as_deref()).filter(|w| *w != worktree) {
        tail += &format!(" {}", tmux::shell_quote(w));
    }
    tail
}

/// The sections every local queue worker's rules end with, after the rules from Settings and the project's: the
/// secrets rules, the queue link rule, the worker's own rules, the tick and cleanup rules, and agent `name`'s name.
pub(super) fn worker_sections(name: &str, model: Option<&str>) -> Vec<String> {
    vec![tmux::secrets_rules(), queue_link_rules(), WORKER_RULES.to_string(), worker_tick_rules(), worker_cleanup_rules(model), crate::names::rule(name)]
}

/// The rule a worker on Fable gets after its own: how to add items to the queue when its item asks for that
/// (`harness queue cleanup`, main.rs `queue_cleanup`). Empty on any other model, which that command refuses.
pub(super) fn worker_cleanup_rules(model: Option<&str>) -> String {
    if model != Some("fable") {
        return String::new();
    }
    prompts::text(include_str!("../../../prompts/worker-cleanup.md")).to_string()
}

/// The rule every worker gets after its own: how to tick a box of its item's checklist (main.rs `item_tick`).
pub(super) fn worker_tick_rules() -> String {
    prompts::text(include_str!("../../../prompts/worker-tick.md")).to_string()
}
