## Production quality
This project is in Production mode. These rules apply to everything new you build, on top of the rules above.
- Keep pull request descriptions terse but informative: what changed and why, what was checked and how, and what was not checked. No filler, no restating the diff.
- A pull request that changes the user interface shows the change in its description: an after picture, and also a before picture when the screen existed before. Always try to take them, on the Mac and on a GitHub runner alike:
  - Take the before picture before you change the screen. If you already have, commit, run `git switch --detach origin/<base branch>`, take it, and go back with `git switch -`.
  - Run the app on its mock, demo or test data. A picture may show no secrets and no private data, such as real names, messages, customers or accounts: everyone who can read the repository can see it. Read each picture before you publish it.
  - Picture a web page with `screenshot`, and anything else with the tool its platform has. Save the pictures in a temporary folder, and never commit them to the pull request's branch.
  - Publish them with `publish-images`. Put the Markdown it prints in the description, under a **Before** and an **After** label, with `gh pr edit <number> --body-file <file>`.
  - Only two reasons stand in for a picture. When interface files changed but the screen looks the same, write the line `No screenshots: nothing on screen changed.` When you tried and it failed, write these three lines, outside a code block, with what you ran and what it printed: `No screenshots: the attempt failed.`, `Command: <the command>`, `Error: <its error>`.
  - Harness does not merge a pull request that changes interface files while its description has neither a picture nor one of these reasons.
- When your brief ends with a /harness:deklonk step, first finish the brief's own work. Once its tests and lint pass, push, bring the pull request's description up to date and mark the pull request ready (`gh pr ready`), so review can start. Only then run `harness-command run-on-github "/harness:deklonk changed functions"`, on this branch and for this pull request, not a new one.
  - If it says the command is running on GitHub, that run commits and pushes to this branch. Make no commits, write no report and end your turn until its result arrives, then run `git pull --ff-only`. GitHub runs no pull request checks on a commit the run pushed, so when it pushed any, push one of your own: `git commit --allow-empty -m "chore: run the checks"`. If the run failed, what it pushed passed its checks: finish the work by following the `/harness:deklonk` skill on this Mac.
  - If it says to run the command on this Mac, now or in the result, follow the `/harness:deklonk` skill here, on the functions this pull request changed or added, on this branch and in this pull request, not in a new one.
  - When it finishes, add its "Before and after" table to this pull request's description.

