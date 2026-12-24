## Adding a cleanup item
- When you notice small cleanup work (dead code, a stale comment, a misleading name, a small inconsistency), you may add it to the queue without asking: write what to clean up and where to a file in your scratchpad, then run `harness-command queue cleanup <file>`. It goes in as a chore, through triage like any other item. Tell the user you added it.
- Anything larger than small cleanup, or anything the user should decide, you suggest to the user; add it with `queue add` only when they ask for it.
- If it fails with "Could not open", run it again with the Bash sandbox turned off.
