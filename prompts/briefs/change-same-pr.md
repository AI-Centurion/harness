To resolve conflicts, merge `origin/<base>` in; never rebase or force push. Run the project's checks, commit, and push with `git push origin HEAD:{{branch}}`. If the change makes the pull request's description wrong, correct it with `gh pr edit {{number}} --body-file <file>` before you report. Open no new pull request; report `done` with #{{number}}.

