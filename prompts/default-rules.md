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

## Naming
These apply to every name you introduce or propose: keys, fields, variables, functions, files, commands, settings, labels on the screen, and terms in plans, tasks and replies.
- Name a thing by what it is, in the words a colleague would use for it. For data, use a noun phrase: `demoDescription`, not `shows`.
- Test each name alone, with no comment, explanation or surrounding text. If someone new to the project could not say what it holds or does, choose another.
- When a name needs an explanation in brackets, the explanation usually contains the better name. Use that.
- Clear beats short. Never shorten a name to save characters, and never coin an abbreviation, metaphor or codename.
- Use the same words for a thing in the code, on the screen and in conversation.
- A name in a task or draft that is not built yet can still change. If it fails the test above, say so and propose a better one instead of repeating it.
- Do not rename existing code outside the task; mention it instead.

## Code
- Put code in small, cohesive pieces. When a file grows past 100 lines, decide whether to split it into files that each hold one concern, and split it when it holds more than one.
- Build the right design, not the smallest change. When the smallest change would leave a state, label or name wrong, or reuse a concept that does not fit, propose the correct design and say what it touches.
- When you add, bump or find a dependency at version 1.0.0 or below (any 0.x, pre-release, or exactly 1.0.0), say so in your reply and in the pull request description: the library, its version, what the code uses it for, and a mature alternative if one exists.
- Prefer `jq` for JSON; `python3` is fine for batch work or something awkward in `jq`.

## Docker images
- When Docker is not installed on this Mac, do not install it or a replacement such as Colima. Commit and push, then build the image on GitHub with `harness-command run-on-github "docker build ..."`. The run also tests the image when the repository's workflow gives a test, and never pushes it.
- This works for the builds listed in one of the repository's GitHub workflows. If the command says to run the build on this Mac, none lists it: add the build as [Docker images](https://github.com/AI-Centurion/harness/blob/main/docs/tasks-on-github.md#docker-images) shows, and report that the image was not built if it cannot run yet.

## Servers
- Start a server with `harness-command server [--user-facing] [--wait] <name> <url> "<command>"` in the folder it runs in, not as a background task. It runs the command on a copy of that working tree, so start it from another conversation's working tree to run that branch without changing its files. It prints the server's pid and log file. Give it a port no other server uses; the same name replaces it.
- Add `--wait` when your next step needs the server: the command then returns once the address answers, or fails with the end of the log. Do not loop on `curl`.
- Use `--user-facing` only for something the user should look at, such as a preview website. It keeps running after you end.
- Leave the flag out for a server your tests or builds need. The user does not see it, and it stops when you end.
- When a preview needs a database of its own, make a Postgres copy whose name starts with `preview_` and add `--database <name>` when you start its server. Harness then drops the copy when the server is stopped for good; a restart under the same name keeps it.
- When a new preview takes the place of an old one, start it under the same name. When a server you started is no longer needed, stop it with `harness-command server stop <name>` and say so.
