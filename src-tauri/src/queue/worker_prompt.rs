//! The worker's prompt and command line.

use super::*;

/// The first message of `item`'s worker, starting with `tmux::HORSE` because Harness writes it: where it works, whether
/// it resumes an earlier worker's tree, the open pull request it works on and the checks that failed there, then
/// `brief`, the item's own text and its images.
pub(super) fn worker_prompt(item: &QueueItem, folder: &str, branch: &str, worktree: &str, report: &Path, resumed: bool, brief: &str) -> String {
    let id = item.id;
    let mut prompt = format!("{}Main checkout: {folder}\nItem number: {id}\nBranch: {branch}\nWorking tree: {worktree}\nReport file: {}\n", tmux::HORSE, report.display());
    if resumed {
        prompt.push_str("\nAn earlier worker on this item left the working tree; continue its work there.\n");
    }
    // Here, not only in the brief: a triager's rewrite can drop it, and a pull request into the branch is squash-merged,
    // which loses a merge of the base branch and brings its conflicts back.
    if let (Some("checks" | "conflict" | "change"), Some(n)) = (item.kind.as_deref(), item.pr_number) {
        prompt.push_str(&format!("\nThis item works on open pull request #{n}. Commit on top of `origin/{branch}` and push with `git push origin HEAD:{branch}`. Make no other branch and open no new pull request; report `done` with #{n}.\n"));
    }
    if let Some(failure) = &item.pr_failure {
        prompt.push_str(&format!("\nThis item's pull request is open, and its checks failed after the last worker stopped. {failure}\nOnce pushed, report `done` with the number again.\n"));
    }
    prompt.push_str(&format!(
        "\nThe brief:\n\nDescription: {}\nSize: {}\n\n{}\n\nThe item as the user wrote it:\n\n{}\n",
        item.description.as_deref().unwrap_or_default(),
        item.size.as_deref().unwrap_or_default(),
        brief.trim(),
        item.text.trim()
    ));
    if !item.images.is_empty() {
        prompt.push_str("\nImages that come with it; Read each one:\n");
        item.images.iter().for_each(|i| prompt.push_str(&format!("- {i}\n")));
    }
    prompt
}

/// What follows `claude`'s own arguments in a worker's command: the prompt file, read then removed (`prompt_file`, None
/// when the prompt goes in as JSON), then `--add-dir` with `worktree` and the other trees of `prs`.
pub(super) fn command_tail(prompt_file: Option<&Path>, worktree: &str, prs: &[db::MergedPr]) -> String {
    let mut tail = String::new();
    // The prompt file is removed once read; `--add-dir` takes every word after it, so it comes last.
    if let Some(f) = prompt_file {
        tail += &format!(" \"$(cat {f} && rm {f})\"", f = tmux::shell_quote(&f.to_string_lossy()));
    }
    tail += &format!(" --add-dir {}", tmux::shell_quote(worktree));
    for w in prs.iter().filter_map(|pr| pr.worktree.as_deref()).filter(|w| *w != worktree) {
        tail += &format!(" {}", tmux::shell_quote(w));
    }
    tail
}

/// The rule a worker on Fable gets after its own: how to add items to the queue when its item asks for that
/// (`harness queue cleanup`, main.rs `queue_cleanup`). Empty on any other model, which that command refuses.
pub(super) fn worker_cleanup_rules(model: Option<&str>) -> String {
    if model != Some("fable") {
        return String::new();
    }
    prompts::fill(prompts::text(include_str!("../../../prompts/worker-cleanup.md")), &[("harness", &prompts::harness())])
}

/// The rule every worker gets after its own: how to tick a box of its item's checklist (main.rs `item_tick`).
pub(super) fn worker_tick_rules() -> String {
    prompts::fill(prompts::text(include_str!("../../../prompts/worker-tick.md")), &[("harness", &prompts::harness())])
}
