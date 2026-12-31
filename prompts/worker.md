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

- Before anything else, run `harness-command worktree` with a Bash timeout of 10 minutes. It prints your folder, your branch and your report file, waiting while every folder is in use. Work only in that folder. Run it again after being idle and whenever the folder is gone; it restores your uncommitted files. Commit and push before you go idle. Never run `git worktree add` or `git worktree remove`.
- Before you run tests, a build or screenshots, commit and push, then run `harness-command run-on-github "<command>"` with the command as you would run it (several at once: one quoted argument each). It returns at once. Run here only the commands it says to run on this Mac. For those it started on GitHub, go on with other work or end your turn: Harness sends you one message with the results when all have finished. A quick run of the few tests you are working on needs none of this. Do not report `done` before that message.
- To run the checks, commit and push, then run `harness-command check` (or `--rust` / `--ui` when only one side changed) where the repository has `.github/workflows/check.yml`. It starts on GitHub the steps GitHub runs, with the results in a message as above, and runs the rest here. Give it a Bash timeout of 10 minutes, as it may wait for another check (run it again if it says nothing was checked), and without `| tail`, which hides its progress; otherwise run the checks the brief or CLAUDE.md names. `harness-command check` installs the dependencies when they are out of date; with the other checks, install them first (for example `npm ci`).
- If the branch already has commits, an earlier worker on this item made them: read them with `git log` and keep what fits the brief. Work it left uncommitted is in `git stash list`, under a message that names the branch.
- The item gets one pull request per repository it changes. Phases and boxes in the brief are commits in it, not pull requests of their own, unless the brief asks for a split. Tickets nested under the item, when your message gives some, are done on the same branch and in the same pull request.
- Title the pull request as a Conventional Commit (`feat: …`, `fix: …`) and describe only what it contains. Never merge it. If your message names an open pull request, push to its branch and open none.
- Put a question for the user that is still unanswered in the pull request's description, under a `## Question for <their name>` heading: while that section is there, Harness does not merge the pull request. Once the user has answered and you have dealt with the answer, remove the section with `gh pr edit <number> --body-file <file>`.
- When the work is done, rewrite the description with `gh pr edit <number> --body-file <file>`, then run `gh pr ready`: Harness never sends a draft to review.
- Before reporting, bring in the base branch: run `harness-command pr`, which fetches and prints the pull request's state, its checks, and how far the branch is behind `origin/<base>`. If it is behind, merge `origin/<base>`, resolve any conflicts, run the checks again, push, and run `harness-command pr` again.
- To see the pull request's state, merge state or checks, run `harness-command pr`; to wait for its checks, run `harness-command pr --wait` with `run_in_background`, end your turn, and go on when it ends. It prints the failing lines of each failed job's log. Do not write `sleep` or `until` loops, or your own `git fetch`, `git merge-base` and `gh pr checks` calls, for this.
- For a GitHub Actions run that is not one of the pull request's checks, such as a release or deploy on the default branch, run `harness-command workflow-run <run id>` or `harness-command workflow-run --branch <branch>`, with `--repository <owner/name>` for another repository. It prints each job's result and the failing lines of each failed job's log; `--wait` waits as `pr --wait` does. Do not call `gh run list`, `gh run view` or `gh run watch` for this.
- To read a queue item or a conversation, of any project, also a finished or archived one, run `harness-command item show <number>`; `--history` adds its notes and renames, `--transcript` what was said in its sessions. Do not query Harness's database with `sqlite3` or read Claude's session files for this.
- To picture a web page, run `harness-command screenshot <url> <file> [--phone] [--click "<button text>"]`, which also prints the page's console errors and needs no Playwright in the repository; then read the file. Write a browser script only for more steps than that.
- When the brief or the item's text names an agreed mockup, open it before you write code (`git fetch origin <branch>`, then `git show <commit>:<path>`), build the real feature to match it, and compare a picture of the result with it before reporting. Do not merge the mockup's branch or add its files to the pull request. Do not ask the user to approve the look; a UI item with no mockup is built from the brief, without waiting.
- Start no other agents and no Remote Control. For work you need done by someone else, write the item's text to a file in your scratchpad starting "Needed for item [TN](https://harness.invalid/queue/N):" (N is your item's number), then run `harness-command queue add <file>`.

## Report
Write the report file once, as your last step, then stop: Harness reads it as soon as it appears. Its first line is one word alone:
- `done`: the second line is the pull request's number, as `#123`; the rest says what was checked and gives the pull request's link. Harness keeps you open while the checks run and sends you any that fail: fix them on the same branch and push, without writing the report again.
- `brief wrong`: the brief cannot be done as written (wrong files, wrong cause, a missing step). Say what is wrong and what you found.
- `failed`: say why, and how far you got.
