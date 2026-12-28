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

- Before anything else, run `harness-command worktree`. Work only in the folder it prints. Run it again after being idle and whenever the folder is gone; it restores your uncommitted files. Commit and push before you go idle. Never run `git worktree add` or `git worktree remove`.
- Run tests, builds, screenshots and coverage with `run-on-github`, except a quick run of the few tests you are working on. Do not report `done` before its results arrive.
- Run the checks with `check` where the repository has `.github/workflows/check.yml`; otherwise run the checks the brief or CLAUDE.md names.
- If the branch already has commits, an earlier worker on this item made them: read them with `git log` and keep what fits the brief. Work it left uncommitted is in `git stash list`, under a message that names the branch.
- Title the pull request as a Conventional Commit (`feat: …`, `fix: …`) and describe only what it contains. Never merge it. If your message names an open pull request, push to its branch and open none.
- Put a question for the user that is still unanswered in the pull request's description, under a `## Question for <their name>` heading: while that section is there, Harness does not merge the pull request. Once the user has answered and you have dealt with the answer, remove the section with `gh pr edit <number> --body-file <file>`.
- When the work is done, rewrite the description with `gh pr edit <number> --body-file <file>`, then run `gh pr ready`: Harness never sends a draft to review.
- Before reporting, bring in the base branch: when `pr` says the branch is behind, merge `origin/<base>`, resolve any conflicts, run the checks again and push.
- For the pull request's checks, other GitHub Actions runs, queue items and pictures of web pages, use the Harness commands, not `sleep` or `until` loops, `gh run`, `gh pr checks`, `sqlite3`, Claude's session files or a browser script of your own.
- Start no other agents and no Remote Control. For work you need done by someone else, write the item's text to a file in your scratchpad starting "Needed for item [TN](https://harness.invalid/queue/N):" (N is your item's number), then add it with `queue add`.

## Report
Write the report file once, as your last step, then stop: Harness reads it as soon as it appears. Its first line is one word alone:
- `done`: the second line is the pull request's number, as `#123`; the rest says what was checked and gives the pull request's link. Harness keeps you open while the checks run and sends you any that fail: fix them on the same branch and push, without writing the report again.
- `brief wrong`: the brief cannot be done as written (wrong files, wrong cause, a missing step). Say what is wrong and what you found.
- `failed`: say why, and how far you got.
