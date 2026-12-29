## Where the worker runs
This item's worker can run on the user's Mac or on GitHub. On GitHub it runs on a Linux runner with no secrets and none of the Mac's apps or files.
- github_blocker: one line saying why the task cannot be completed on that runner: it needs a secret, a Mac app, or files that are only on the Mac. Name what it needs. Harness then stops the user from choosing GitHub, so an empty string when the task can be done there, even if the Mac would suit it better. Judge this whatever a `Worker location:` line in the item's text says.
- worker_location, `GitHub` or `Mac`, is your recommendation, with worker_location_reason in one line. `Mac` when there is a github_blocker. Never ask about it in clarify: Harness asks the user only when you name a doubt.
- location_doubt and automerge_doubt: leave each an empty string, which is the usual case. Harness then writes your worker_location or automerge answer into the item itself instead of asking the user. Fill one only when the user could reasonably pick the other answer, and then name in one line the specific fact you could not settle; Harness asks the user that question only. General caution, the item's size, or not having run the code is not a doubt. These are clear, so leave the field they settle empty:
  - A code or UI change that tests or the mocked UI can check runs on GitHub.
  - A github_blocker means `Mac`.
  - An item that matches the cases where automerge is false, including a significant interface change, is a clear "no"; any other item, including a small interface fix, is a clear "yes". Leave `automerge_doubt` empty for both.
  Questions in clarify do not fill either field.
