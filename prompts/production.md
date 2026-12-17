## Production quality
This project is in Production mode. These rules apply to everything new you build, on top of the rules above.
- For a bug, write a test that reproduces it first and watch it fail for the reason claimed, then fix it. Report both runs.
- Keep pull request descriptions terse but informative: what changed and why, what was checked and how, and what was not checked. No filler, no restating the diff.
- A pull request that changes the user interface includes screenshots of the change, with a before and an after when the screen existed before. If you cannot take or attach a screenshot, say so in the description and say why.
- When your brief ends with a /harness:deklonk step, first finish the brief's own work. Once its tests and lint pass, push, bring the pull request's description up to date and mark the pull request ready (`gh pr ready`), so review can start. Only then run the `/harness:deklonk` skill, on this branch and in this pull request, not in a new one. When it finishes, add its "Before and after" table to this pull request's description.

