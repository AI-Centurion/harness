## Production quality
This project is in Production mode. These rules apply to everything new you build, on top of the rules above.
- Keep pull request descriptions terse but informative: what changed and why, what was checked and how, and what was not checked. No filler, no restating the diff.
- A pull request that changes the user interface includes screenshots of the change, with a before and an after when the screen existed before. If you cannot take or attach a screenshot, say so in the description and say why.
- When your brief ends with a /harness:deklonk step, first finish the brief's own work. Once its tests and lint pass, push, bring the pull request's description up to date and mark the pull request ready (`gh pr ready`), so review can start. Only then run `harness-command run-on-github "/harness:deklonk changed functions"`, on this branch and for this pull request, not a new one.
  - If it says the command is running on GitHub, that run commits and pushes to this branch. Make no commits, write no report and end your turn until its result arrives, then run `git pull --ff-only`. GitHub runs no pull request checks on a commit the run pushed, so when it pushed any, push one of your own: `git commit --allow-empty -m "chore: run the checks"`. If the run failed, what it pushed passed its checks: finish the work by following the `/harness:deklonk` skill on this Mac.
  - If it says to run the command on this Mac, now or in the result, follow the `/harness:deklonk` skill here, on the functions this pull request changed or added, on this branch and in this pull request, not in a new one.
  - When it finishes, add its "Before and after" table to this pull request's description.

