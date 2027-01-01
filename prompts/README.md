# Prompts

The text Harness gives its agents. Each file is compiled into the app with `include_str!` and read through
`src-tauri/src/prompts.rs`:

- The loader drops the file's last newline. Every file ends with one; a file whose text itself ends with a newline
  ends with a blank line.
- A comment at the very top of a file (from `<!--` on line one to the first line that ends with `-->`) is for the
  reader and never reaches the agent.
- `{{name}}` is a placeholder the code fills when it sends the text, for example `{{number}}` (a pull request's number) or `{{branch}}`. Agents run Harness's commands as `harness-command`,
  which is on the PATH they start with.

## What makes up each agent's prompt

The system prompt files are joined in this order, with a blank line between them; a part that is empty is left out.

| Agent | System prompt, in order | First message |
| --- | --- | --- |
| Worker | Persona the triager picked (`personas/*.md`, as `--agent`); then appended: `commands.md` with what `harness-command --help` prints (on a GitHub runner, `github-runner/help.txt`), the rules from Settings (`default-rules.md` until the user saves their own), the project's instructions and, in Production, `production.md`, then `queue-links.md`, `worker.md`, `agent-name.md` with the agent's name (names.rs) | Written in queue.rs `start_worker`: the project contexts, the brief (the triager's, or one of `briefs/*.md` for follow-up work on a pull request) and the item. While its pull request is open: `messages/checks-failed.md` when the checks fail, `messages/dirty-done.md` when it reports `done` with uncommitted files, `messages/unfinished-github-runs.md` when it does so before its results from GitHub came, `messages/screenshots-missing.md` when, in Production, it changes interface files and its description has neither a picture nor a valid reason, `messages/pr-comments.md` when someone with write access, or a review bot, comments on it (queue/pr_comments.rs). After a usage limit: `messages/continue.md`. When what it started on GitHub has finished: `messages/github-results.md`. When Harness starts after an update that added `harness` commands: `messages/new-commands.md` |
| Triager | Its persona's instructions (`personas/triager.md`, editable in Settings), then the list of personas, then the project contexts' folder map (context_map.rs `section`), then, in Production, `production-triage.md` | The item, then one of `messages/triage-report.md`, `messages/triage-note.md` or `messages/triage-follow-up.md`, then the other projects its `move_to` may name (queue.rs `other_projects_section`) |
| Mapper | Its persona's instructions (`personas/context-mapper.md`) | Written in context_map.rs: the context's folders and files with their line counts, or after a merge the pull request's diff and the entries it may change |
| Judge | Its persona's instructions (`personas/judge.md`) | The pull request's title, description and diff |
| Leftover reviewer | Its persona's instructions (`personas/leftover-reviewer.md`) | Written in queue/leftover_work.rs: the queue item, the work left in a working tree, and what the default branch changed in its files since |
| Conversation | Persona (`personas/chat.md`); then appended: `commands.md` as for a worker (not for a persona without Bash), the rules from Settings, the project's instructions and `production.md` as for a worker, then `queue-links.md`, `conversation.md`, `conversation-cleanup.md` (Fable only), `conversation-harness.md` (when the Harness tools are running), `agent-name.md` with the agent's name | The user's text; for a Clarify item, `messages/clarify.md` with the triager's questions and the user's answers from the item's page, or `messages/brief-wrong.md` with the brief and the worker's report. For leftover work Harness saved from a working tree, `messages/leftover-work.md`. When the triager asks again while it is open: `messages/clarify-again.md` with the new questions and answers. When what it started on GitHub has finished: `messages/github-results.md`. When Harness starts after an update that added `harness` commands: `messages/new-commands.md` |

A conversation Harness opens itself at start, when the default rules changed and the user saved rules of their own,
has `rules-talk.md` as its first message, with the user's rules, the new default and the diff between them
(src-tauri/src/rules/talk.rs). It asks one question: use the new default, keep their rules, or go through the
changes; its agent saves the outcome with the `choose_rules` tool, which also restores the previous rules. The
update stays waiting, with a line in the sidebar, until one of those three is saved; app start opens one
conversation per default. `past-rules/` holds every earlier text of
`default-rules.md`: saved rules equal to one of them are replaced with the new default without asking. When you
change `default-rules.md`, copy its old text there as the next file and add it to `PAST` in rules.rs.

## Briefs for follow-up work

`briefs/` holds the briefs Harness writes itself when a pull request merged, its checks failed, it conflicts with its
base branch, the user asked for a change on it, or the user pressed a step of its Code quality menu (`briefs/tests.md`, `split.md`, `mutation.md`, `clean.md`, and `deklonk.md` for Run all, each ending with `briefs/quality-pr.md`, the pull request into its branch). `briefs/detached.md` goes inside all but the first, and `briefs/conflict-merge.md` (merge each pull request once its checks pass) inside `briefs/conflicts.md`, for a conflict item on several pull requests, which only earlier versions added.

## Overnight items

`overnight/` holds the items Harness adds itself at 4 am to each idle project when "Improve idle projects overnight"
is on in Settings (src-tauri/src/overnight.rs): `overnight/deklonk.md` for every such project, and
`overnight/security.md` on Fable for a Production project. The security item adds one queue item per finding, which
only a worker on Fable may do.

## Timers on GitHub

`timer-on-github.md` holds the rules of a timer's run on GitHub. It is not compiled into the app:
`github-runner/timer.js` reads it from Harness's `main` on the runner and leaves out the comment at its top. The run's
first message, the timer's prompt and its open issues, comes from `github-runner/timer-prompt.js`.

## Deklonk on GitHub

`production.md`, `briefs/deklonk.md` and `overnight/deklonk.md` each have the agent start the deklonk skill on
GitHub with `harness-command run-on-github`, which the help in its prompt describes. In a repository whose `.github/workflows/deklonk.yml` accepts the command, a GitHub
runner does the work and pushes it to the worker's branch; elsewhere the worker follows the skill on this Mac. A worker on a
GitHub runner follows it there: it gets the `harness` plugin with its launch (`plugins::harness_plugin_files`). The
commands in the three files must be options of that workflow.
