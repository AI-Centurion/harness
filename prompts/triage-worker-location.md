## Where the worker runs
This item's worker can run on the user's Mac or on GitHub. On GitHub it runs on a Linux runner with no secrets and none of the Mac's apps or files.
- github_blocker: one line saying why the task cannot be completed on that runner: it needs a secret, a Mac app, or files that are only on the Mac. Name what it needs. Harness then stops the user from choosing GitHub, so an empty string when the task can be done there, even if the Mac would suit it better. Judge this whatever a `Worker location:` line in the item's text says.
- worker_location, `GitHub` or `Mac`, is your recommendation, with worker_location_reason in one line. `Mac` when there is a github_blocker. Harness asks the user, so never ask about it yourself.
