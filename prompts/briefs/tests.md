## Files

## Approach
Add unit tests for the code pull request #{{number}} ({{title}}) adds, before it merges. {{detached}}

List the files that pull request changed with `gh pr diff {{number}} --name-only`. Follow steps 0 to 3 of the `/harness:deklonk` skill on them, and stop there: its targets are the functions that pull request changed or added, as its step 1 says, and step 3 pins each one with tests to 100% coverage, changing test files only (plus at most a trivial seam in its own commit). Do not run mutation testing or refactor. The pull request's description has a table with a row per target: function, branches, coverage before and after. {{pr}}
