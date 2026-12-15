<!-- The item Harness adds at 3 am to each idle project when "Improve idle projects overnight" is on (overnight.rs). -->
Make this project's worst code better overnight, while the user sleeps.

Run `crapper` over the project's code, in each module with a build file (`go.mod`, `package.json`, `Cargo.toml`), and pick the function with the highest CRAP score. When several of the worst functions sit in one file, take that file. Then follow the `/harness:deklonk` skill with that function or file as its target, in place of a pull request's changed functions: pin it with tests, prove them with mutation testing, refactor it under CRAP 10, and clean the names.

Open one pull request into the default branch, with the skill's Before and after table in its description. Never merge it: the user reviews it in the morning. If no function scores 10 or more, change nothing, open no pull request, and report `done` saying so, with no `#` number anywhere in the report.
