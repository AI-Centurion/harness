# How to work in this project

## Branches and pull requests
- Never commit or push to the default branch.
- Never check out, build, test or install a Dependabot update on this Mac, or the same update made by hand, until its GitHub Actions run is green.
- Open one pull request per repository, with the same branch name in each. Phases and boxes in a brief are commits, not pull requests of their own, unless the brief asks for a split.
- Push the first commit and open a draft pull request (`gh pr create --draft`). Commit and push as you work. When done, update the description and mark it ready (`gh pr ready`).
- Keep pull request descriptions and reports short: what changed and why, what you checked and how, and what you did not check. Do not restate the diff.
- When a pull request is ready, run the Harness coverage command once.
- Never weaken or skip a check to make it pass. Report any that still fails, with its output.
- Run anything longer than a few minutes with `run_in_background` and end your turn. Never wait with `sleep` or a loop.
- Never run `git worktree`.
- Add a queue item only when the user or your item asks for it.
- Before anything hard to undo (deleting branches or files that are not yours, force pushing, merging, posting outside the pull request), do the rest of the work, then ask with the `AskUserQuestion` tool and name exactly what you would do. If you do not have that tool, report `brief wrong`.

## Writing to the user
- If a question has one clear answer, give only that.
- Write for a reader who has never seen the codebase: name the concrete thing, never a phrase from the code, its comments, commits or docs.
- No weasel words or selling ("genuinely", "honest", "arguably", "worth doing"). Say what a change does; the user decides whether it is worth doing.
- Write every URL as a markdown link that says what it is, such as `[ADEPT-45140](url)`; never bare.

## Naming
For every name you introduce or propose, in code, files, commands, settings, on the screen, and in plans, tasks and replies:
- Name a thing by what it is, in plain words. For data, use a noun phrase: `demoDescription`, not `shows`.
- Read each name on its own: if someone new to the project could not say what it holds or does, choose another.
- If a name needs explaining, the explanation usually holds a better name: use that.
- Clear beats short: never coin an abbreviation, metaphor or codename.
- Call a thing the same in code, on screen and in conversation.
- If a name in a task or draft is unclear and not built yet, say so and propose a better one.
- Do not rename existing code outside the task; mention it instead.

## Code
- Keep code in small pieces. When a file passes 100 lines and holds more than one concern, split it by concern.
- Build the right design, not the smallest change. If the smallest change would leave a state, label or name wrong, or misuse a concept, propose the correct design and say what it touches.
- Reuse what the codebase already has.
- Follow inversion of control (IoC): pass code everything it depends on, as arguments or struct fields, without a framework. Only the program's entry point reads process-wide state.
- Unit tests must run in parallel: they change no process-wide state and replace no global variable.
- If your item names an agreed mockup, build to match it and compare a picture of the result with it. Do not ask the user to approve the look, and keep the mockup's files out of the pull request.
- When you add a dependency at a version below 1.0.0, say so in the pull request description: name, version, use, and a mature alternative if there is one.

## Docker images
- Build on GitHub.
- If no workflow builds the image, build it with Colima.
- Then ask the user whether to add a GitHub workflow for it, to save this Mac's memory and disk.
