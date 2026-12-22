// What the main area shows: a row (by its key), or one of
// the pull requests of the repository at the folder `cwd` by number, or one of the Markdown files
// of the folder `cwd`. `file` is an important file's absolute path and `label` its row label.
// `tree`: `file` was picked in a file tree in the session panel, so it is read with read_file, not read_markdown.
// `metrics`: the selected project's Metrics, shown in place of the queue; with `global`, the metrics of every project.
// `branch`: `file` is a path a branch of the repository at `cwd` changed, renamed from `from`; its diff is shown.
// `issue`: an issue of the GitHub repository at the folder `cwd`, by number.
// `ticketIssue`: the GitHub issue linked to a queue item, by the item's id.
// `jiraIssue`: a Jira issue, by its address.
// `run`: the session id of a System project helper run, whose transcript is shown, titled `label`.
// `timer`: one of the project's timers by id, or "new" for the form that adds one.
export type View = { session: string; pr?: number; cwd?: string; file?: string; tree?: boolean; branch?: string; from?: string; artifact?: string; issue?: number; ticketIssue?: number; jiraIssue?: string; run?: string; timer?: number | "new"; label?: string; metrics?: boolean; global?: boolean };
// A view read back from storage; a pull request, issue or file saved by an older version, without its folder, is dropped.
export const readView = (v: any): View | null =>
  typeof v?.session === "string" && ((v.pr === undefined && v.issue === undefined && v.file === undefined) || typeof v.cwd === "string") ? v : null;
