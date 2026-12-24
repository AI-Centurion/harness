## Files

## Approach
Pull request #{{number}} conflicts with its base branch. On its branch `{{branch}}`: `git fetch origin`, `git merge --ff-only origin/{{branch}}` (GitHub may be ahead), then `git merge origin/{{base}}`. Resolve each conflict keeping the behaviour of both sides, run the project's checks, commit the merge as a normal commit on the branch and push with `git push origin HEAD:{{branch}}`. Bring the base branch in by merging only: never rebase, never force push. Open no new pull request.

Do not merge the pull request: once its checks pass, Harness merges it, or leaves it open when it waits for the user.
