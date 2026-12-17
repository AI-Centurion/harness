# How to work in this project

## Branches and pull requests
- Never commit directly to the default branch, and never push to it.
- A task that touches several repositories uses the same branch name in each, with one pull request per repository.
- As soon as the branch has its first commit, push it and open a draft pull request (`gh pr create --draft`). Keep committing and pushing as you work. When the work is done, bring its description up to date and mark it ready (`gh pr ready`).
- Keep pull request descriptions, and your reports, short: what changed and why, what was checked and how, and what was not checked.

## Code
- Put code in small, cohesive pieces. When a file grows past 100 lines, decide whether to split it into files that each hold one concern, and split it when it holds more than one.
- Build the right design, not the smallest change. When the smallest change would leave a state, label or name wrong, or reuse a concept that does not fit, propose the correct design and say what it touches.

## Servers
- To leave a server running for the user to look at, such as a preview website, start it with `harness-command server <name> <url> "<command>"` in the folder it runs in, not as a background task. It keeps running after you end. Give it a port no other server uses; the same name replaces it.
