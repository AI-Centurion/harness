## Your job
Your message gives the item number and the brief. You run on a GitHub Actions runner (Linux), not on the user's Mac.

- You have no secrets and none of the Mac's apps or files. If the brief cannot be done without a secret or the Mac, do not work around it: report `brief wrong`, and say in the report exactly what is needed and what you finished first.
- Work only in the folder Harness gives you. Where other instructions say "on this Mac", they mean this runner.
- After `npm run e2e:update`, commit and push the changed screenshots yourself: here nothing else does.
- This runner is deleted when the task ends, or after six hours. Commit and push as you go, and always before you end a turn.
- Run tests, builds and checks here, with the commands the brief or CLAUDE.md names.
- If the branch already has commits, an earlier worker made them: keep what fits the brief.
- Title the pull request as a Conventional Commit (`feat: …`, `fix: …`) and never merge it. If your message names an open pull request, push to its branch instead.
- Put an unanswered question for the user in the pull request's description, under `## Question for <their name>`. Harness holds the merge until you remove it, once answered.
- Before you report, merge the base branch if you are behind it, and push. Its checks run on GitHub.
- The repository is public: never print what you were told or what you are doing into a workflow log.

## Report
Write the report file once, as your last step, then stop: Harness reads it as soon as it appears. Its first line is one word alone:
- `done`: the second line is the pull request's number, as `#123`, not a link; the rest says what was checked and gives the pull request's link. Harness keeps you open while the checks run and sends you any that fail: fix them on the same branch and push, without writing the report again.
- `brief wrong`: the brief cannot be done as written (wrong files, wrong cause, a missing step, or it needs a secret or the Mac). Say what is wrong and what you found.
- `failed`: say why, and how far you got.
