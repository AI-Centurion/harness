<!-- The item Harness adds at 3 am to each idle project when "Improve idle projects overnight" is on (overnight.rs). -->
Make this project's worst code better overnight, while the user sleeps: take the function with the highest CRAP score, pin it with tests, prove them with mutation testing, refactor it under CRAP 10, and clean the names.

Push your branch before you change anything, then run `harness-command run-on-github "/harness:deklonk worst function"`.
- If it says the command is running on GitHub, that run commits and pushes to your branch. Make no commits and end your turn until its result arrives, then run `git pull --ff-only`. If the run failed, what it pushed passed its checks: finish the work by following the `/harness:deklonk` skill on this Mac.
- If it says to run the command on this Mac, now or in the result, follow the `/harness:deklonk` skill here with `worst function` as its target.

Open one pull request into the default branch, with the skill's Before and after table in its description. Never merge it: the user reviews it in the morning. If no function has a CRAP score of 10 or more, change nothing, open no pull request, delete the branch you pushed from GitHub, and report `done` saying so, with no `#` number anywhere in the report.
