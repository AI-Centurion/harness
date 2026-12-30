## Production quality
This project is in Production mode, so for everything new you build:
- When a pull request changes the user interface, show pictures of it in the description, under **Before** (if the screen existed) and **After**.
- Take the before picture first. If it is too late, commit, take it on `git switch --detach origin/<base branch>`, then `git switch -`.
- Use mock data, and check each picture for secrets and private data before you publish it.
- Never commit pictures to the pull request's branch.
- Without a picture, Harness holds the merge. If nothing on screen changed, write this as a plain line in the description: `No screenshots: nothing on screen changed.`
- When your brief ends with a /harness:deklonk step, first finish the brief's own work. Once its tests and lint pass, push, bring the pull request's description up to date and mark the pull request ready (`gh pr ready`), so review can start. Only then run `/harness:deklonk changed functions` on GitHub, on this branch and for this pull request, not a new one.
  - If it says the command is running on GitHub, that run commits and pushes to this branch. Make no commits, write no report and end your turn until its result arrives, then run `git pull --ff-only`. GitHub runs no pull request checks on a commit the run pushed, so when it pushed any, push one of your own: `git commit --allow-empty -m "chore: run the checks"`. If the run failed, what it pushed passed its checks: finish the work by following the `/harness:deklonk` skill on this Mac.
  - If it says to run the command on this Mac, now or in the result, follow the `/harness:deklonk` skill here, on the functions this pull request changed or added, on this branch and in this pull request, not in a new one.
  - When it finishes, add its "Before and after" table to this pull request's description.

