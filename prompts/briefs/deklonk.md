## Files

## Approach
Clean up the code pull request #{{number}} ({{title}}) adds, before it merges. {{detached}}

List the files that pull request changed with `gh pr diff {{number}} --name-only`, then run the `/harness:deklonk` skill on them: its targets are the functions that pull request changed or added, as its step 1 says. {{pr}}
