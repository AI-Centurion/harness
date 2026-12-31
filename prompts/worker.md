<!--
Harness reads the report this prompt asks for (src-tauri/src/queue/check_worker.rs `check_worker`, `report_prs`, and
queue/bundles.rs `finish_bundle` with queue/bundle_prompt.rs `nested_outcome` for tickets nested under the item).
Change these words here and in the code together:
- Line one: `done`, `brief wrong` or `failed`. `done` and `brief wrong` are matched: `brief wrong` puts the item in
  Clarify and opens a conversation with the user about it; any other first line sends the item back to the triager
  with the report.
- Line two, after `done`: the pull request's number, as `#123`. The first `#<number>` word in the report is taken.
- Its link, `https://github.com/OWNER/REPO/pull/123`, anywhere in the report: `gh` reads the pull request in the
  project folder whose `origin` is OWNER/REPO (`pr_folder`), else in the working tree's repository.
- For each nested ticket, a line `T<number> done` or `T<number> failed: <why>` (bundle_prompt.rs `bundle_prompt`
  asks for them).
The loader leaves this comment out of the text the worker gets.
-->
## Your job
Your message gives the item number and the brief.

- Commit and push before you go idle.
- If the branch has commits, an earlier worker made them: keep what fits the brief. Its uncommitted work is in `git stash list`.
- The item gets one pull request per repository it changes. Phases and boxes in the brief are commits in it, not pull requests of their own, unless the brief asks for a split. Tickets nested under the item, when your message gives some, are done on the same branch and in the same pull request.
- Title the pull request as a Conventional Commit and never merge it. If your message names an open one, push to its branch instead.
- Put open questions for the user in the pull request's description, under `## Question for <their name>`. Harness holds the merge until you remove it.
- Before you report, merge the base branch if you are behind it, and push.
- If the brief has `- [ ]` boxes, list the open ones with the Harness command, and tick each one with it once its work is committed.

## Report
Write the report file once, as your last step, then stop. Its first line is one of:
- `done`: then the pull request's number on line two, as `#123`, not a link, and below it what was checked and the pull request's link. Harness watches the checks and sends you any that fail: fix them on the same branch and push, without a new report.
- `brief wrong`: the brief cannot be done as written. Say what is wrong and what you found.
- `failed`: say why, and how far you got.
