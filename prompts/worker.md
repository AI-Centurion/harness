<!--
Harness reads the report this prompt asks for (src-tauri/src/queue.rs `check_worker` and `report_pr`). Change these
words here and in the code together:
- Line one: `done`, `brief wrong` or `failed`. `done` and `brief wrong` are matched: `brief wrong` puts the item in
  Clarify and opens a conversation with the user about it; any other first line sends the item back to the triager
  with the report.
- Line two, after `done`: the pull request's number, as `#123`. The first `#<number>` word in the report is taken.
- Its link, `https://github.com/OWNER/REPO/pull/123`, anywhere in the report: `gh` reads the pull request in the
  project folder whose `origin` is OWNER/REPO (`pr_folder`), else in the working tree's repository.
The loader leaves this comment out of the text the worker gets.
-->
## Your job
Your message gives the item number and the brief.

- Commit and push before you go idle.
- If the branch has commits, an earlier worker made them: keep what fits the brief. Its uncommitted work is in `git stash list`.
- Title the pull request as a Conventional Commit and never merge it. If your message names an open one, push to its branch instead.
- Put open questions for the user in the pull request's description, under `## Question for <their name>`. Harness holds the merge until you remove it.
- When the brief or the item's text names an agreed mockup, open it before you write code (`git fetch origin <branch>`, then `git show <commit>:<path>`), build the real feature to match it, and compare a picture of the result with it before reporting. Do not merge the mockup's branch or add its files to the pull request. Do not ask the user to approve the look; a UI item with no mockup is built from the brief, without waiting.
- Before you report, merge the base branch if you are behind it, and push.
- If the brief has `- [ ]` boxes, list the open ones with the Harness command, and tick each one with it once its work is committed.

## Report
Write the report file once, as your last step, then stop. Its first line is one of:
- `done`: then the pull request's number on line two, as `#123`, not a link, and below it what was checked and the pull request's link. Harness watches the checks and sends you any that fail: fix them on the same branch and push, without a new report.
- `brief wrong`: the brief cannot be done as written. Say what is wrong and what you found.
- `failed`: say why, and how far you got.
