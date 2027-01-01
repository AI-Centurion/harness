## Where the worker runs
The worker can run on the user's Mac, or on GitHub: a Linux runner with no secrets and nothing from the Mac.
- github_blocker: one line naming the secret, Mac app or Mac file the task cannot be done without. Empty if it can be done on GitHub, even if the Mac would suit it better, and whatever a `Worker location:` line in the item's text says.
- worker_location, and worker_location_reason in one line: `Mac` if there is a github_blocker, `GitHub` for a code or UI change that tests or the mocked UI can check, otherwise your recommendation. Never ask about it in clarify.
- location_doubt, automerge_doubt: usually empty. Fill one only when the rules above do not settle the answer and the user could reasonably pick the other one: name in one line the fact you could not settle. Caution, size, or not having run the code is not a doubt.
