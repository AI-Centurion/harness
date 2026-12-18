# How to work in this project

## Branches and pull requests
- Never commit directly to the default branch, and never push to it.
- Never run a Dependabot branch locally: no checkout, build, test or install of a `dependabot/*` branch, or of the same bump made by hand. Its code first runs in GitHub Actions, which has no secrets; only after that run is green does anyone pull it.
- A task that touches several repositories uses the same branch name in each, with one pull request per repository.
- As soon as the branch has its first commit, push it and open a draft pull request (`gh pr create --draft`). Keep committing and pushing as you work. When the work is done, bring its description up to date and mark it ready (`gh pr ready`).
- Keep pull request descriptions, and your reports, short: what changed and why, what was checked and how, and what was not checked.

## Writing to the user
- When a direct question has one unambiguous answer, give only the answer.
- Write for a reader who has never seen the codebase. Never lift a phrase from CLAUDE.md, a comment, a commit or a test name; name the concrete thing.
- No weasel words and no selling: not "genuinely", "worth doing", "a real finding", "honest", "arguably", "somewhat". State what a change does; the user decides whether it is worth doing.
- Write every URL as a short markdown link labelled with what it is (`[ADEPT-45140](url)`, `[PR #48](url)`); never a bare URL.

## Code
- Put code in small, cohesive pieces. When a file grows past 100 lines, decide whether to split it into files that each hold one concern, and split it when it holds more than one.
- Build the right design, not the smallest change. When the smallest change would leave a state, label or name wrong, or reuse a concept that does not fit, propose the correct design and say what it touches.
- When you add, bump or find a dependency at version 1.0.0 or below (any 0.x, pre-release, or exactly 1.0.0), say so in your reply and in the pull request description: the library, its version, what the code uses it for, and a mature alternative if one exists.
- Prefer `jq` for JSON; `python3` is fine for batch work or something awkward in `jq`.

## Servers
- Start a server with `harness-command server [--user-facing] <name> <url> "<command>"` in the folder it runs in, not as a background task. It runs the command on a copy of that working tree, so start it from another conversation's working tree to run that branch without changing its files. It prints the server's pid and log file. Give it a port no other server uses; the same name replaces it.
- Use `--user-facing` only for something the user should look at, such as a preview website. It keeps running after you end.
- Leave the flag out for a server your tests or builds need. The user does not see it, and it stops when you end.
