// The queue item that asks a worker to move a project's instructions into its repository's CLAUDE.md.
export const moveToClaudeMdPrompt = (path: string, text: string) => `Please add the standing instructions below to the CLAUDE.md at the root of the repository in ${path}. Create CLAUDE.md if it does not exist.

Background: the user wrote these instructions in the Harness app, which until now added them to the startup rules of every Claude Code session it started in this project, so you may recognise them from your own rules. They are not in CLAUDE.md yet. The app has now removed them from its settings, so CLAUDE.md will be the only place they live.

- Put each instruction where it fits in the file's existing sections instead of appending everything at the end. Keep the user's wording unless it must change to fit.
- Leave out anything CLAUDE.md already says.
- Work as you normally do: make the change on a new branch, open a pull request, and leave the merge to the user.

The instructions are everything between the BEGIN and END lines:

----- BEGIN INSTRUCTIONS -----
${text}
----- END INSTRUCTIONS -----`;
