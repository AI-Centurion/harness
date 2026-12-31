import { type QueueItem } from "../util";
import { useShowPane } from "../chat";
import { useMergeFlow } from "./useMergeFlow";
import { usePendingMerge } from "./usePendingMerge";
import { usePullRequest } from "./usePullRequest";
import { MergedNote } from "./MergedNote";
import { PullRequestPage } from "./PullRequestPage";

// The app's New chat dialog, opened from the pull request page: `error` from the last start, `onOpen` on opening, and
// `onStart` starting the conversation, false when it could not.
export type ChatStarter = { error: string | null; onOpen: () => void; onStart: (text: string, images: string[], model?: string) => Promise<boolean> };

export type DiffViewProps = {
  project: string;
  // The project's name, for the chat dialog.
  name: string;
  cwd: string;
  number: number;
  workers: QueueItem[];
  multi: boolean;
  chat: ChatStarter;
  onMerged: () => void;
  onOpenPr: (number: number) => void;
  onSent: () => void;
  onWorker: (id: number) => void;
};

// A pull request's diff, one column, refreshed every 30 seconds (5 while waiting to merge, so the checks stay current), with a
// button to squash-merge it, first updating its branch with the base branch if GitHub requires that.
// `cwd` is its repository's folder; `workers` are the queue's items with a worker, so a change goes to the one kept
// for this pull request; `multi` names the repository wherever the number is shown, for a project with several folders.
// `onWorker` opens a queue worker's agent log, as the Agents list does.
export function DiffView(props: DiffViewProps) {
  const flow = useMergeFlow(props.cwd, props.number, props.onMerged);
  const { fetched, pr, refreshError, firstLoad, headMoved } = usePullRequest(props.cwd, props.number, flow.merge === "waiting", flow.reload);
  usePendingMerge(flow, fetched);
  const title = pr && typeof pr === "object" ? `${pr.title} (#${props.number})` : `#${props.number}`;
  useShowPane({ kind: "pr", key: `${props.cwd}#${props.number}`, name: title, pane: null });
  if (pr === null) return <p className="muted">Loading…</p>;
  if (typeof pr === "string") return <p className="muted">{pr}</p>;
  if (flow.merged) return <MergedNote note={flow.mergeNote} onClose={props.onMerged} />;
  return <PullRequestPage {...props} pr={pr} flow={flow} refreshError={refreshError} firstLoad={firstLoad} headMoved={headMoved} />;
}
