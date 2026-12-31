// What a project's red count in the sidebar counts, and what a click on the project opens.
import { isRelevantPr } from "./project/prFilters";
import { hasWorkingAgent } from "./project/agentPrs";
import { prVisibility, type Project, type PullRequest, type QueueItem, type Repo, type Row, type Session, showsDependabot, type View } from "./util";

// What waits on the user in one project: each question as the view or queue item id that opens it, each pull request
// ready to merge as the view that opens it, how many of the questions are items in Clarify, whose dot shows only in the
// queue pane, and whether an agent has stopped until the user acts (the count pulses).
type Waiting = { questions: (View | number)[]; clarifyItems: number; prs: View[]; blocked: boolean };

// A folder's open pull requests and the branches of its working trees.
type FolderPrs = { list: PullRequest[]; trees: Repo["worktrees"] };

// Each session and each queue worker waiting on the user (a question, a permission prompt, a secret request), each item
// whose triager has questions for the user, and each pull request ready to merge in the project's folders.
function findWaiting(p: Project, rows: Row[], queue: QueueItem[], workers: QueueItem[], prsOfFolder: (cwd: string) => FolderPrs): Waiting {
  const asking = workers.filter((w) => w.project_id === p.id && w.agent_asking);
  const rowSessions = dropWorkerSessions(rows, asking);
  const cwds = [...new Set(rows.flatMap((r) => r.cwds))];
  const clarifies = listUnaskedClarifies(p, queue, asking);
  return {
    questions: [...rowSessions.flatMap((r): View[] => (r.session.asking ? [{ session: r.key }] : [])), ...asking.map((w) => w.id), ...clarifies.map((i) => i.id)],
    clarifyItems: clarifies.length,
    prs: cwds.flatMap((c) => listReadyPrViews(p, c, prsOfFolder(c), workers)),
    blocked: rowSessions.some((r) => !!r.session.blocked) || workers.some((w) => w.project_id === p.id && !!w.agent_blocked),
  };
}

// The rows with a session, less those whose session is an asking worker's: that worker counts once, as the worker.
function dropWorkerSessions(rows: Row[], asking: QueueItem[]): { key: string; session: Session }[] {
  return rows.flatMap((r) =>
    r.session && !asking.some((w) => w.worker_session_id && w.worker_session_id === r.session!.sessionId) ? [{ key: r.key, session: r.session }] : [],
  );
}

// The project's items whose triager has questions for the user, less those whose questions conversation is asking
// already: that conversation counts once, as itself.
function listUnaskedClarifies(p: Project, queue: QueueItem[], asking: QueueItem[]): QueueItem[] {
  return queue.filter((i) => i.project_id === p.id && i.state === "clarify" && !asking.some((w) => w.parent_id === i.id && w.spawn_kind === "clarify"));
}

// The pull requests in folder `cwd` that are ready to merge, concern the user and have no agent mid-turn on them, as the
// views that open them. As SessionPanel's `relevant`, less "commented on", which the sweep does not fetch. None for a
// repository set to show none.
function listReadyPrViews(p: Project, cwd: string, { list, trees }: FolderPrs, workers: QueueItem[]): View[] {
  if (prVisibility(p, cwd) === "none") return [];
  const relevant = (pr: PullRequest) => isRelevantPr(pr, p.id, { dependabot: showsDependabot(p, cwd), commented: false, checkedOut: trees.some((w) => w.branch === pr.headRefName) });
  const repoList = [{ cwd, worktrees: trees, branches: [] }];
  return list.filter((pr) => relevant(pr) && pr.readyToMerge && !hasWorkingAgent({ ...pr, cwd }, workers, repoList)).map((pr): View => ({ session: "project", pr: pr.number, cwd }));
}

// The one thing a click on a project opens: its only red item, however many are blue; else, when nothing is red, its
// only blue item (an `unreadKey`). A view, or a queue item's id: a worker key (`w`) gives its item's id too, which opens
// that worker. Null for anything else, and the click restores the project's last view.
function pickSoleTarget({ questions, prs }: Waiting, unread: string[]): View | number | null {
  const red = [...questions, ...prs];
  if (red.length === 1) return red[0];
  if (red.length || unread.length !== 1) return null;
  const [kind, id] = unread[0].split("\n");
  return kind === "s" ? { session: id } : Number(id);
}

export { type FolderPrs, findWaiting, pickSoleTarget, type Waiting };
