## Files

## Approach
Refactor the code pull request #{{number}} ({{title}}) adds until every function it changed or added scores CRAP under 10, before it merges. {{detached}}

List the files that pull request changed with `gh pr diff {{number}} --name-only`. Follow steps 0, 1, 2, 5 and 6 of the `/harness:deklonk` skill on them: its targets are the functions that pull request changed or added that score CRAP 10 or more. Step 5 refactors each one, without changing what it does, until it and every function taken out of it score under 10, or reports it when only code the pull request did not change keeps it at 10 or more; a target below 100% coverage gets the tests step 3 describes first, in a commit of their own. Step 6 runs the `clean-code` skill on the functions step 5 made or changed. The pull request's description has a table with a row per target and per new function: function, branches, coverage and CRAP before and after. {{pr}}
