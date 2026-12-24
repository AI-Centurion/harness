## Files

## Approach
Clean up the code pull request #{{number}} ({{title}}) adds, before it merges. {{detached}}

{{pr}}

On a GitHub runner, list the files that pull request changed with `gh pr diff {{number}} --name-only` and follow the `/harness:deklonk` skill on them there: its targets are the functions that pull request changed or added, as its step 1 says.

On the user's Mac, push the new branch before you change anything, then run `harness-command run-on-github --pull-request {{number}} "/harness:deklonk changed functions"`.
- If it says the command is running on GitHub, that run commits and pushes to your new branch. Make no commits and end your turn until its result arrives, then run `git pull --ff-only` and open the pull request with the result's "Before and after" table in its description. If the run failed, what it pushed passed its checks: finish the work by following the `/harness:deklonk` skill on this Mac.
- If it says to run the command on this Mac, now or in the result, list the files that pull request changed with `gh pr diff {{number}} --name-only` and follow the `/harness:deklonk` skill on them here: its targets are the functions that pull request changed or added, as its step 1 says.

If nothing was changed, delete the new branch from GitHub.
