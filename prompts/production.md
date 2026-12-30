## Production quality
This project is in Production mode, so for everything new you build:
- When a pull request changes the user interface, show pictures of it in the description, under **Before** (if the screen existed) and **After**.
- Take the before picture first. If it is too late, commit, take it on `git switch --detach origin/<base branch>`, then `git switch -`.
- Use mock data, and check each picture for secrets and private data before you publish it.
- Never commit pictures to the pull request's branch.
- Without a picture, Harness holds the merge. If nothing on screen changed, write this as a plain line in the description: `No screenshots: nothing on screen changed.`
- If your brief ends with a /harness:deklonk step, do it last: run `/harness:deklonk changed functions` on GitHub, for this branch and pull request.
  - While it runs on GitHub, commit nothing and write no report. When its result arrives, run `git pull --ff-only`. If it pushed commits, start the checks with `git commit --allow-empty -m "chore: run the checks"` and push.
  - Add its "Before and after" table to the pull request's description.
