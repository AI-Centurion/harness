## Files

## Approach
Run mutation testing on the code pull request #{{number}} ({{title}}) adds, before it merges. {{detached}}

List the files that pull request changed with `gh pr diff {{number}} --name-only`. Follow steps 0, 1, 2 and 4 of the `/harness:deklonk` skill on them, and stop there: its targets are the functions that pull request changed or added, as its step 1 says. Step 4 needs each target at 100% coverage first; write the tests step 3 describes for any target below it. Kill every surviving mutant in a target with a test, changing test files only. Do not refactor. The pull request's description has a table with a row per target: function, coverage, and mutants caught out of the total. {{pr}}
