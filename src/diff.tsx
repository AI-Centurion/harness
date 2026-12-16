import { Fragment, memo, type ReactNode, type RefObject, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "./transport";
import { DictatedTextarea } from "./dictation";
import { baseName, type Conflict, deklonkOn, forgetMergedPr, openLink, plural, type PullRequest, QUEUE_LINK, queueConflicts, type QueueItem, useDialogButton, useDraft, usePoll, useRefocus, workOn } from "./util";
import { AgentIcon, CodeIcon, DocumentIcon, ExternalIcon, GitHubIcon, Icon, PullIcon } from "./icons";
import { NewItemDialog } from "./queue";
import { useShowPane } from "./chat";
import { highlight, lowlight, Markdown, RepoImage } from "./markdown";

// One pull request with its diff parsed into files, as `pull_request_diff` returns it.
type PullRequestDiff = {
  number: number;
  title: string;
  headRefName: string;
  headRefOid: string;
  baseRefName: string;
  url: string;
  state: string;
  isDraft: boolean;
  mergeable: string;
  mergeStateStatus: string;
  // Non-null once auto-merge is on: GitHub merges the pull request when its requirements are met.
  autoMergeRequest: object | null;
  // Whether the repository allows auto-merge.
  autoMergeAllowed: boolean;
  reviewRequested: boolean;
  mine: boolean;
  createdAt: string;
  author: Person | null;
  // Null when GitHub could not be asked; `state` is null for someone asked who has not reviewed yet.
  reviewers: (Person & { state: string | null })[] | null;
  // `runs`: each check run and commit status, with the step a running GitHub Actions job is on (else its name).
  // `result` tells skipped and cancelled checks apart for their mark; missing from lists stored by an older version.
  checks: PullRequest["checks"] & { runs?: { name: string; state: "running" | "passed" | "failed"; result?: RunResult; step: string; startedAt?: string | null; completedAt?: string | null }[] };
  body: string;
  files: DiffFile[];
  // Missing from views saved by an older version; null when GitHub could not be asked.
  commits?: Commit[] | null;
};

// A commit's first message line and commit date. `fromBase` names the base branch when the commit merges it in; for
// another merge commit, `pr` is the pull request into this one's branch behind the branch merged in, if any.
type Commit = { oid: string; message: string; date: string; fromBase?: string | null; pr: { number: number; title: string; url: string } | null };

// While `open`, Escape or a click outside `box` calls `close`.
function useDismiss(open: boolean, close: () => void, box: RefObject<HTMLElement | null>) {
  useEffect(() => {
    if (!open) return;
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && close();
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || close();
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
}

// "N commits ▾", opening in place a list of the pull request's commits, oldest first; a merge of the base branch reads
// "merged from <base>".
function CommitList({ commits, onOpenPr }: { commits: Commit[]; onOpenPr: (number: number) => void }) {
  const [open, setOpen] = useState(false);
  return (
    <span className="pr-commits">
      <button className="pr-commits-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {plural(commits.length, "commit", "commits")} {open ? "▴" : "▾"}
      </button>
      {open && (
        <ol className="pr-commits-list">
          {commits.map((c) => (
            <li key={c.oid}>
              <span className="pr-commit-message">{c.fromBase ? <span className="muted">merged from {c.fromBase}</span> : c.message}</span>
              <time className="muted" dateTime={c.date}>
                {new Date(c.date).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}
              </time>
              {c.pr && (
                <a className="pr-commit-pr" href={c.pr.url} onClick={(e) => (e.preventDefault(), e.metaKey ? openLink(e.currentTarget.href, true) : onOpenPr(c.pr!.number))}>
                  <PullIcon /> #{c.pr.number} {c.pr.title}
                </a>
              )}
            </li>
          ))}
        </ol>
      )}
    </span>
  );
}

// A GitHub account (a team has a name and no login); `name` is the real name, empty or missing if it has none.
type Person = { login?: string | null; name?: string | null };
const who = (p: Person) => (p.login && p.name ? `${p.login} (${p.name})` : p.login || p.name || "");

// A diff's lines and files, as src-tauri/src/git.rs `parse_diff` makes them.
type DiffLine = { kind: "hunk" | "add" | "del" | "ctx"; text: string; old?: number; new?: number };
type DiffFile = {
  path: string;
  from: string;
  status: "" | "added" | "deleted" | "renamed";
  binary: boolean;
  add: number;
  del: number;
  lines: DiffLine[];
  // Lines past the caps, counted but not drawn.
  left: number;
};

const Counts = ({ f }: { f: { add: number; del: number } }) => (
  <span className="counts">
    <span className="added">+{f.add}</span> <span className="removed">−{f.del}</span>
  </span>
);

// Drawn only while its file is open; memo on the file, which DiffView keeps the same object until the head commit changes,
// so a refresh never highlights again.
// shortcut: lines are highlighted one at a time, so a multi-line comment or string is coloured only on lines
// where its delimiters appear; highlight whole hunks if that matters.
const DiffBody = memo(function DiffBody({ f }: { f: Pick<DiffFile, "path" | "lines"> }) {
  const ext = /\.([^./]+)$/.exec(f.path)?.[1]?.toLowerCase();
  const lang = ext && lowlight.registered(ext) ? ext : null;
  return (
    <div className="diff-body">
      <table>
        <tbody>
          {f.lines.map((l, i) => (
            <tr key={i} className={l.kind}>
              <td className="num">{l.old}</td>
              <td className="num">{l.new}</td>
              <td className="code">
                {lang && l.kind !== "hunk" && l.text.length <= 2000 ? (
                  <>
                    {l.text[0]}
                    {highlight(lang, l.text.slice(1))}
                  </>
                ) : (
                  l.text
                )}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
});

type MergeState = "idle" | "confirm" | "updating" | "waiting" | "merging" | "merged" | "cancelling";
type Run = NonNullable<PullRequestDiff["checks"]["runs"]>[number];
type Tokens = [number, number, number, number];
// To the worker kept for this pull request while its checks run (`holder`), else a new item at the front of the queue.
type SendRequest = (instruction: string, kind?: string) => Promise<string>;

// The merge's progress, its error, and the note a merge leaves (a clean-up step that failed). After a merge from this view:
// three seconds on the merged screen, then `onMerged`; a note stays until closed.
function useMergeFlow(cwd: string, number: number, onMerged: () => void) {
  const [merge, setMerge] = useState<MergeState>("idle");
  // Bumped to reload the pull request at once.
  const [reload, setReload] = useState(0);
  // The head commit before the update; until GitHub shows a newer one, the loaded state is stale.
  const [updatedFrom, setUpdatedFrom] = useState("");
  const [mergeError, setMergeError] = useState<string | null>(null);
  const [mergeNote, setMergeNote] = useState("");
  const mergeFocus = useRefocus();
  const merged = merge === "merged";
  useEffect(() => {
    if (!merged || mergeNote) return;
    const timer = setTimeout(onMerged, 3000);
    return () => clearTimeout(timer);
  }, [merged, mergeNote]);
  const fail = (e: unknown) => {
    setMergeError(String(e));
    mergeFocus.arm();
    setMerge("idle");
  };
  // Every way a merge from this view ends merged comes through here.
  const finish = (note: string) => {
    forgetMergedPr(cwd, number);
    setMergeNote(note);
    setMerge("merged");
  };
  const reloadNow = () => setReload((n) => n + 1);
  return { cwd, number, merge, setMerge, reload, reloadNow, updatedFrom, setUpdatedFrom, mergeError, setMergeError, mergeNote, mergeFocus, merged, fail, finish };
}
type MergeFlow = ReturnType<typeof useMergeFlow>;

const joinNotes = (...notes: (string | undefined)[]) => notes.filter(Boolean).join(" ");

function mergeAtHead(flow: MergeFlow, head: string) {
  flow.setMerge("merging");
  flow.setMergeError(null);
  invoke<{ reviewer: string; note: string; conflicts: Conflict[] }>("merge_pull_request", { cwd: flow.cwd, number: flow.number, head }).then(({ reviewer, note, conflicts }) => {
    queueConflicts(flow.cwd, conflicts);
    flow.finish(joinNotes(reviewer, note));
  }, flow.fail);
}

type PendingMerge = { state: "waiting" | "merged" | "failed"; reviewer?: string; note?: string; error?: string };

// A merge waiting for checks runs in the back end (prs.rs `wait_to_merge`), so it goes on when this view closes.
// On opening, a wait still going shows as waiting; each 5 s reload while waiting asks how it ended.
function askPendingMerge(flow: MergeFlow, opening: boolean) {
  return invoke<PendingMerge | null>("pending_merge", { cwd: flow.cwd, number: flow.number }).then(
    (r) => showPendingMerge(flow, r, opening),
    () => {},
  );
}

function showPendingMerge(flow: MergeFlow, r: PendingMerge | null, opening: boolean) {
  if (!r) return;
  if (r.state === "waiting") {
    if (opening) flow.setMerge((m) => (m === "idle" ? "waiting" : m));
  } else if (r.state === "merged") {
    flow.finish(joinNotes(r.reviewer, r.note));
  } else if (r.state === "failed") {
    flow.fail(r.error ?? "");
  }
}

function usePendingMerge(flow: MergeFlow, fetched: unknown) {
  useEffect(() => void askPendingMerge(flow, true), [flow.cwd, flow.number]);
  useEffect(() => {
    if (flow.merge === "waiting") void askPendingMerge(flow, false);
  }, [fetched]);
}

// `afterHead`: the head commit before "Update and merge", so the wait holds back until GitHub shows the update.
function waitToMerge(flow: MergeFlow, afterHead: string) {
  return invoke("wait_to_merge", { cwd: flow.cwd, number: flow.number, afterHead }).then(() => flow.setMerge("waiting"), flow.fail);
}

function startWaiting(flow: MergeFlow) {
  flow.setMergeError(null);
  flow.setUpdatedFrom("");
  void waitToMerge(flow, "");
}

function cancelMerge(flow: MergeFlow) {
  if (flow.merge === "waiting") void invoke("cancel_wait_to_merge", { cwd: flow.cwd, number: flow.number }).catch(() => {});
  flow.mergeFocus.arm();
  flow.setMerge("idle");
}

type UpdateAndMerge = { state: "merged" | "scheduled" | "wait"; note?: string; conflicts?: Conflict[] };

function updateAndMerge(flow: MergeFlow, head: string) {
  flow.setMerge("updating");
  flow.setMergeError(null);
  flow.setUpdatedFrom(head);
  invoke<UpdateAndMerge>("update_and_merge", { cwd: flow.cwd, number: flow.number, head }).then((r) => applyUpdateResult(flow, r, head), flow.fail);
}

function applyUpdateResult(flow: MergeFlow, r: UpdateAndMerge, head: string) {
  if (r.state === "merged") {
    queueConflicts(flow.cwd, r.conflicts);
    flow.finish(r.note ?? "");
  } else if (r.state === "wait") {
    void waitToMerge(flow, head);
  } else {
    flow.setMerge("idle");
    flow.reloadNow();
  }
}

// Runs `cmd` with `busy` on, shows its error with the merge's, then reloads the pull request.
function runThenReload(flow: MergeFlow, cmd: string, args: Record<string, unknown>, busy: (on: boolean) => void) {
  busy(true);
  flow.setMergeError(null);
  invoke(cmd, { cwd: flow.cwd, number: flow.number, ...args })
    .catch((e) => flow.setMergeError(String(e)))
    .finally(() => {
      busy(false);
      flow.reloadNow();
    });
}

// The pull request polled every 30 seconds (5 while `waiting` to merge) and at once when `reload` changes. Until the first
// fetch answers, the view saved by the last one (src-tauri/src/db.rs `pr_views`); after a failed fetch, the last good view,
// with the error in `refreshError`.
function usePullRequest(cwd: string, number: number, waiting: boolean, reload: number) {
  const [fetched] = usePoll<PullRequestDiff>("pull_request_diff", cwd, true, waiting ? 5000 : 30000, number, undefined, reload);
  const [saved, setSaved] = useState<PullRequestDiff | null>(null);
  useEffect(() => {
    invoke<PullRequestDiff | null>("saved_pull_request_diff", { cwd, number }).then(setSaved, () => {});
  }, [cwd, number]);
  const lastGood = useRef<PullRequestDiff | null>(null);
  if (fetched !== null && typeof fetched === "object") lastGood.current = fetched;
  const pr = lastGood.current ?? saved ?? fetched;
  const refreshError = typeof fetched === "string" && pr !== fetched ? fetched : null;
  return { fetched, pr, refreshError };
}

// Each fetch brings new objects; keeping the files while the head commit is unchanged keeps DiffBody's memo,
// so a refresh never highlights again.
function useKeptFiles(pr: PullRequestDiff) {
  const kept = useRef<{ head: string; files: DiffFile[] }>({ head: "", files: [] });
  if (pr.headRefOid !== kept.current.head) kept.current = { head: pr.headRefOid, files: pr.files };
  return kept.current.files;
}

// The current time, updated each second while `ticking`.
function useNow(ticking: boolean) {
  const [now, setNow] = useState(Date.now());
  useEffect(() => {
    if (!ticking) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [ticking]);
  return now;
}

function useApproval(cwd: string, number: number) {
  const [approve, setApprove] = useState<"idle" | "approving" | "approved">("idle");
  const [approveError, setApproveError] = useState<string | null>(null);
  const start = (requested: boolean) => {
    setApprove("approving");
    setApproveError(null);
    invoke(requested ? "approve_pull_request" : "add_reviewer_and_approve", { cwd, number }).then(
      () => setApprove("approved"),
      (e) => {
        setApproveError(String(e));
        setApprove("idle");
      },
    );
  };
  return { approve, approveError, start };
}

// Why the pull request cannot merge yet, or null. UNKNOWN mergeability (GitHub still computing it after a push) does not block.
function describeMergeBlock(pr: PullRequestDiff, deklonk: number | null) {
  if (deklonk) return "Waiting for its deklonk ticket";
  if (pr.isDraft) return "Draft";
  if (pr.mergeable === "CONFLICTING" || pr.mergeStateStatus === "DIRTY") return "Has conflicts";
  if (pr.mergeStateStatus === "BLOCKED") return "Blocked by branch rules";
  return null;
}

function makeRequestSender(cwd: string, number: number, pr: PullRequestDiff, ref: string, holder: QueueItem | undefined): SendRequest {
  return (instruction, kind = "change") =>
    holder
      ? invoke("send_to_pane", { pane: holder.worker_pane, text: `In pull request ${ref} (${pr.title}, branch ${pr.headRefName}): ${instruction}` }).then(
          () => "Sent to the agent working on it.",
        )
      : invoke<string>("add_finishing_item", {
          cwd,
          kind,
          number,
          title: pr.title,
          branch: pr.headRefName,
          note: kind === "change" ? instruction : "",
        }).then(describeQueueResult);
}

const describeQueueResult = (r: string) =>
  r === "started" ? "Started the existing conflict item." : r === "skipped" ? "An agent is already resolving its conflicts." : "Added to the front of the queue.";

// First start to last finish of the runs, or to `now` while one is going (`now` null when none is); empty before any has started.
function formatChecksElapsed(runs: Run[], now: number | null) {
  const starts = runs.flatMap((r) => (r.startedAt ? [Date.parse(r.startedAt)] : []));
  if (!starts.length) return "";
  const ends = runs.flatMap((r) => (r.completedAt ? [Date.parse(r.completedAt)] : []));
  const secs = Math.max(0, Math.round(((now ?? Math.max(...ends, ...starts)) - Math.min(...starts)) / 1000));
  return formatClock(secs);
}

// M:SS, or H:MM:SS from an hour.
function formatClock(secs: number) {
  const hours = secs >= 3600;
  return `${hours ? `${Math.floor(secs / 3600)}:` : ""}${String(Math.floor((secs % 3600) / 60)).padStart(hours ? 2 : 1, "0")}:${String(secs % 60).padStart(2, "0")}`;
}

// The app's New chat dialog, opened from the pull request page: `error` from the last start, `onOpen` on opening, and
// `onStart` starting the conversation, false when it could not.
export type ChatStarter = { error: string | null; onOpen: () => void; onStart: (text: string, images: string[], model?: string) => Promise<boolean> };

type DiffViewProps = {
  project: string;
  // The project's name, for the chat dialog.
  name: string;
  cwd: string;
  number: number;
  workers: QueueItem[];
  production: boolean;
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
function DiffView(props: DiffViewProps) {
  const flow = useMergeFlow(props.cwd, props.number, props.onMerged);
  const { fetched, pr, refreshError } = usePullRequest(props.cwd, props.number, flow.merge === "waiting", flow.reload);
  usePendingMerge(flow, fetched);
  const title = pr && typeof pr === "object" ? `${pr.title} (#${props.number})` : `#${props.number}`;
  useShowPane({ kind: "pr", key: `${props.cwd}#${props.number}`, name: title, pane: null });
  if (pr === null) return <p className="muted">Loading…</p>;
  if (typeof pr === "string") return <p className="muted">{pr}</p>;
  if (flow.merged) return <MergedNote note={flow.mergeNote} onClose={props.onMerged} />;
  return <PullRequestPage {...props} pr={pr} flow={flow} refreshError={refreshError} />;
}

function MergedNote({ note, onClose }: { note: string; onClose: () => void }) {
  return (
    <p className="muted">
      This pull request was merged. {note}{" "}
      {note && (
        <button className="close" onClick={onClose}>
          Close
        </button>
      )}
    </p>
  );
}

const formatPrRef = (cwd: string, number: number, multi: boolean) => `${multi ? `${baseName(cwd)} ` : ""}#${number}`;

// The worker kept for this pull request while its checks run, if any.
const findChecksHolder = (workers: QueueItem[], branch: string) => workers.find((w) => w.state === "checks" && w.branch === branch && w.worker_pane);

// Writes the height of the pinned title and buttons to `--pr-bar-height` on the page, which the file headings sit below;
// the buttons wrap in a narrow window, so the height changes.
function usePrBarHeight() {
  const bar = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = bar.current!;
    const page = el.closest<HTMLElement>(".diff")!;
    const measure = () => page.style.setProperty("--pr-bar-height", `${el.offsetHeight}px`);
    measure();
    const resize = new ResizeObserver(measure);
    resize.observe(el);
    return () => resize.disconnect();
  }, []);
  return bar;
}

// The loaded pull request: its heading, actions, pinned facts, description and files. A merged or closed pull request (a
// child opened from its parent's commits) shows read-only, with only Open on GitHub, Chat and Info.
function PullRequestPage({ project, name, cwd, number, workers, production, multi, chat, onOpenPr, onSent, onWorker, pr, flow, refreshError }: DiffViewProps & { pr: PullRequestDiff; flow: MergeFlow; refreshError: string | null }) {
  const ref = formatPrRef(cwd, number, multi);
  // Input, output, cache read and cache write tokens of the sessions that worked on the branch (src-tauri/src/usage.rs).
  const [tokens] = usePoll<Tokens>("pull_request_tokens", cwd, pr.headRefName !== "", 30000, undefined, pr.headRefName);
  const files = useKeptFiles(pr);
  const description = useDescription(pr.body, cwd);
  const requestDialog = useDialogButton();
  const [openError, setOpenError] = useState<string | null>(null);
  const approval = useApproval(cwd, number);
  const buttons = useIdleButtons();
  const closed = pr.state !== "OPEN";
  const deklonk = deklonkOn(workers, pr.headRefName);
  const holder = findChecksHolder(workers, pr.headRefName);
  const request = makeRequestSender(cwd, number, pr, ref, holder);
  const chatDialog = useDialogButton();
  const pins = usePrPins();
  const facts: FactContext = { pr, files, tokens, closed, busy: workOn(workers, pr.headRefName), onOpenPr, onWorker };
  const unpinned = pins.unpinned(closed);
  const bar = usePrBarHeight();
  return (
    <div className="pane">
      <div className="diff" tabIndex={0} aria-label={`Changes in pull request ${ref}`}>
        <header className="diff-head pr-head">
          <div ref={bar} className="pr-bar">
            <PrHeading pr={pr} reference={ref} />
            <div className="actions">
              <MergeControls pr={pr} flow={flow} deklonk={deklonk} production={production} request={request} buttons={buttons} />
              {!closed && <ApproveButton pr={pr} approval={approval} />}
              <OpenOnGitHubButton cwd={cwd} number={number} onError={setOpenError} />
              {!closed && (
                <button ref={requestDialog.button} className="open" onClick={requestDialog.show}>
                  Request changes
                </button>
              )}
              <button ref={chatDialog.button} className="open" onClick={() => (chat.onOpen(), chatDialog.show())}>
                Chat
              </button>
              <InfoDropdown facts={facts} unpinned={unpinned} onPin={(id, pinned) => pins.set(closed, id, pinned)} />
            </div>
          </div>
          <PrErrors errors={[flow.mergeError, approval.approveError, openError, pins.error, describeRefreshError(refreshError)]} />
          <PinnedFacts facts={facts} unpinned={unpinned} />
        </header>
        {description && <div className="pr-description">{description}</div>}
        <DiffFiles files={files} source={{ cwd, head: pr.headRefOid, base: pr.baseRefName, number }} />
      </div>
      {requestDialog.open && (
        <RequestChangesDialog project={project} cwd={cwd} number={number} reference={ref} holder={holder} request={request} onSent={onSent} onClose={requestDialog.close} />
      )}
      {chatDialog.open && <PrChatDialog project={project} name={name} cwd={cwd} number={number} reference={ref} pr={pr} chat={chat} onClose={chatDialog.close} />}
    </div>
  );
}

const describeRefreshError = (error: string | null) => error && `Could not refresh this pull request: ${error}`;

// `onError` gets the failure, or null once opening works.
function OpenOnGitHubButton({ cwd, number, onError }: { cwd: string; number: number; onError: (error: string | null) => void }) {
  return (
    <button
      className="open github"
      onClick={() => invoke("open_pull_request", { cwd, number }).then(() => onError(null), (e) => onError(String(e)))}
      aria-label="Open on GitHub"
      title="Open on GitHub"
    >
      <GitHubIcon />
      <ExternalIcon />
    </button>
  );
}

type PrDialogProps = { project: string; cwd: string; number: number; reference: string; onClose: () => void };

// `holder`: the worker kept for this pull request, which gets the request in place of the queue.
function RequestChangesDialog({ project, cwd, number, reference, holder, request, onSent, onClose }: PrDialogProps & { holder: QueueItem | undefined; request: SendRequest; onSent: () => void }) {
  return (
    <RequestDialog
      project={project}
      draft={`request:${cwd}#${number}`}
      label={`What should change in pull request ${reference}?`}
      note={holder ? "Sent to the agent working on this pull request." : "Added to the front of the project's queue."}
      onSend={request}
      onSent={onSent}
      onClose={onClose}
    />
  );
}

function PrChatDialog({ project, name, cwd, number, reference, pr, chat, onClose }: PrDialogProps & { name: string; pr: PullRequestDiff; chat: ChatStarter }) {
  return (
    <NewItemDialog
      project={project}
      name={name}
      talk
      subject={`${reference} ${pr.title}`}
      draft={`talk:${cwd}#${number}`}
      error={chat.error}
      onAdd={(text, images, model) => chat.onStart(`About pull request ${reference} (${pr.title}, branch ${pr.headRefName}, ${pr.url}):\n\n${text}`, images, model)}
      onClose={onClose}
    />
  );
}

// HTML comments come from description templates; the renderer would show them as text.
function useDescription(body: string, cwd: string) {
  const text = body.replace(/<!--[\s\S]*?-->/g, "").trim();
  return useMemo(() => text && <Markdown text={text} html cwd={cwd} />, [text, cwd]);
}

// The idle actions' own progress; kept above them so it survives a trip to the merge confirmation and back.
// `resolveAsked`: the head commit conflicts were last asked to be resolved on, so one press sends one request per commit;
// `resolveSent`: where that request went.
function useIdleButtons() {
  const [readying, setReadying] = useState(false);
  const [scheduling, setScheduling] = useState(false);
  const [resolveAsked, setResolveAsked] = useState("");
  const [resolveSent, setResolveSent] = useState("");
  const [deklonkSent, setDeklonkSent] = useState("");
  return { readying, setReadying, scheduling, setScheduling, resolveAsked, setResolveAsked, resolveSent, setResolveSent, deklonkSent, setDeklonkSent };
}
type IdleButtons = ReturnType<typeof useIdleButtons>;

function PrHeading({ pr, reference }: { pr: PullRequestDiff; reference: string }) {
  return (
    <h2>
      {reference} {pr.title}
    </h2>
  );
}

function PrErrors({ errors }: { errors: (string | null)[] }) {
  return <>{errors.map((e, i) => e && <p key={i} className="error">{e}</p>)}</>;
}

type MergeControlsProps = { pr: PullRequestDiff; flow: MergeFlow; deklonk: number | null; production: boolean; request: SendRequest; buttons: IdleButtons };

function MergeControls(props: MergeControlsProps) {
  const { pr, flow } = props;
  if (pr.state !== "OPEN")
    return (
      <span className="muted" role="status">
        {pr.state === "MERGED" ? `Merged into ${pr.baseRefName}` : "Closed"}
      </span>
    );
  if (pr.autoMergeRequest) return <AutoMergeOn flow={flow} />;
  if (flow.merge === "idle") return <IdleActions {...props} />;
  if (flow.merge === "updating" || flow.merge === "waiting") return <MergeProgress pr={pr} flow={flow} />;
  return <ConfirmMerge pr={pr} flow={flow} />;
}

function AutoMergeOn({ flow }: { flow: MergeFlow }) {
  return (
    <>
      <span className="muted" role="status">
        GitHub will merge this when its checks pass.
      </span>
      <button disabled={flow.merge === "cancelling"} onClick={() => runThenReload(flow, "disable_auto_merge", {}, (on) => flow.setMerge(on ? "cancelling" : "idle"))}>
        Cancel
      </button>
    </>
  );
}

// Branch rules that require the branch to be up to date with the base make GitHub refuse the merge until it is.
// GitHub's auto-merge waits only on a base branch rule's requirements (BLOCKED); without one, `gh` merges at once.
// A branch that is behind gets auto-merge from "Update and merge".
const offersAutoMerge = (pr: PullRequestDiff, blocked: string | null) => pr.autoMergeAllowed && blocked === "Blocked by branch rules" && pr.checks.state === "pending";

function IdleActions({ pr, flow, deklonk, production, request, buttons }: MergeControlsProps) {
  const blocked = describeMergeBlock(pr, deklonk);
  const behind = pr.mergeStateStatus === "BEHIND";
  return (
    <>
      <button ref={flow.mergeFocus.ref} className="primary" disabled={blocked !== null} onClick={() => flow.setMerge("confirm")}>
        {behind ? "Update and merge" : "Merge"}
      </button>
      {offersAutoMerge(pr, blocked) && <AutoMergeButton pr={pr} flow={flow} buttons={buttons} />}
      {/* "updating" hides both buttons until this returns. */}
      {behind && <button onClick={() => runThenReload(flow, "update_pull_request_branch", {}, (on) => flow.setMerge(on ? "updating" : "idle"))}>Update branch</button>}
      {pr.isDraft && <ReadyButton flow={flow} buttons={buttons} />}
      {blocked && <span className="muted">{blocked}</span>}
      <DeklonkActions pr={pr} flow={flow} deklonk={deklonk} production={production} buttons={buttons} />
      {blocked === "Has conflicts" && <ConflictActions pr={pr} flow={flow} request={request} buttons={buttons} />}
    </>
  );
}

function AutoMergeButton({ pr, flow, buttons }: { pr: PullRequestDiff; flow: MergeFlow; buttons: IdleButtons }) {
  return (
    <button disabled={buttons.scheduling} onClick={() => runThenReload(flow, "enable_auto_merge", { head: pr.headRefOid }, buttons.setScheduling)}>
      {buttons.scheduling ? "Turning on auto-merge…" : "Merge when checks pass"}
    </button>
  );
}

function ReadyButton({ flow, buttons }: { flow: MergeFlow; buttons: IdleButtons }) {
  return (
    <button disabled={buttons.readying} onClick={() => runThenReload(flow, "ready_pull_request", {}, buttons.setReadying)}>
      {buttons.readying ? "Marking ready…" : "Ready for review"}
    </button>
  );
}

function DeklonkActions({ pr, flow, deklonk, production, buttons }: Omit<MergeControlsProps, "request">) {
  return (
    <>
      {deklonk && (
        <button className="open" onClick={() => openLink(`${QUEUE_LINK}${deklonk}`)}>
          Open #{deklonk}
        </button>
      )}
      {!production && !deklonk && (
        <button className="open" onClick={() => startDeklonk(flow, pr, buttons.setDeklonkSent)}>
          Deklonk
        </button>
      )}
      {buttons.deklonkSent && (
        <span className="muted" role="status">
          {buttons.deklonkSent}
        </span>
      )}
    </>
  );
}

function startDeklonk(flow: MergeFlow, pr: PullRequestDiff, setSent: (text: string) => void) {
  flow.setMergeError(null);
  invoke<string>("add_finishing_item", { cwd: flow.cwd, kind: "deklonk", number: flow.number, title: pr.title, branch: pr.headRefName, note: "", manual: true })
    .then((r) => setSent(r === "skipped" ? "This pull request already has a deklonk item." : "Started a deklonk worker."))
    .catch((e) => flow.setMergeError(String(e)));
}

function ConflictActions({ pr, flow, request, buttons }: Omit<MergeControlsProps, "deklonk" | "production">) {
  const asked = buttons.resolveAsked === pr.headRefOid;
  const resolve = () => {
    buttons.setResolveAsked(pr.headRefOid);
    flow.setMergeError(null);
    request("Resolve conflicts.", "conflict")
      .then(buttons.setResolveSent)
      .catch((e) => {
        flow.setMergeError(String(e));
        buttons.setResolveAsked("");
      });
  };
  return (
    <>
      <button className="open" disabled={asked} onClick={resolve}>
        Resolve conflicts
      </button>
      {asked && (
        <span className="muted" role="status">
          {buttons.resolveSent}
        </span>
      )}
    </>
  );
}

function MergeProgress({ pr, flow }: { pr: PullRequestDiff; flow: MergeFlow }) {
  return (
    <>
      <span className="muted" role="status">
        {flow.merge === "updating" || pr.headRefOid === flow.updatedFrom ? "Updating the branch…" : "Waiting for checks…"}
      </span>
      {flow.merge === "waiting" && <button onClick={() => cancelMerge(flow)}>Cancel</button>}
    </>
  );
}

const describeChecksForMerge = (state: string, behind: boolean) =>
  state === "failed" ? " Checks are failing." : state === "pending" && behind ? " Checks are still running." : "";

function labelConfirmButton(pr: PullRequestDiff, merging: boolean, behind: boolean, waitForChecks: boolean) {
  if (merging) return "Merging…";
  if (behind) return "Update, then squash and merge";
  return `Squash and merge into ${pr.baseRefName}${waitForChecks ? " when checks pass" : ""}`;
}

function ConfirmMerge({ pr, flow }: { pr: PullRequestDiff; flow: MergeFlow }) {
  const behind = pr.mergeStateStatus === "BEHIND";
  const waitForChecks = !behind && pr.checks.state === "pending";
  const note = describeChecksForMerge(pr.checks.state, behind);
  const merging = flow.merge === "merging";
  const confirm = behind ? () => updateAndMerge(flow, pr.headRefOid) : waitForChecks ? () => startWaiting(flow) : () => mergeAtHead(flow, pr.headRefOid);
  return (
    <div
      className="confirm"
      onKeyDown={(e) => {
        if (e.key === "Escape" && flow.merge === "confirm") cancelMerge(flow);
      }}
    >
      {note && <span>{note}</span>}
      <button className="primary" disabled={merging} onClick={confirm}>
        {labelConfirmButton(pr, merging, behind, waitForChecks)}
      </button>
      <button autoFocus disabled={merging} onClick={() => cancelMerge(flow)}>
        Cancel
      </button>
    </div>
  );
}

// Without a request, offer to add yourself first; GitHub refuses reviews of your own pull request.
function ApproveButton({ pr, approval }: { pr: PullRequestDiff; approval: ReturnType<typeof useApproval> }) {
  if (!pr.reviewRequested && pr.mine) return null;
  if (approval.approve === "approved") return <span className="muted">Approved</span>;
  return (
    <button className="open" disabled={approval.approve === "approving"} onClick={() => approval.start(pr.reviewRequested)}>
      {approval.approve === "approving" ? "Approving…" : pr.reviewRequested ? "LGTM" : "Add me as reviewer and LGTM"}
    </button>
  );
}

// What the facts are drawn from.
type FactContext = {
  pr: PullRequestDiff;
  files: DiffFile[];
  tokens: Tokens | string | null;
  closed: boolean;
  busy: ReturnType<typeof workOn>;
  onOpenPr: (number: number) => void;
  onWorker: (id: number) => void;
};

// One fact about the pull request: what it is called under Info, and its markup, null when it has nothing to show.
// `row`: drawn on its own line below the others, not in the wrapping row of facts.
type Fact = { id: string; label: string; row?: boolean; show: (c: FactContext) => ReactNode };

// The pull request's owner/name on GitHub, from its link.
const repoOf = (pr: PullRequestDiff) => pr.url.match(/^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\//)?.[1];

const RepositoryFact = ({ repo }: { repo: string }) => (
  <span>
    <span className="muted">Repository</span> {repo}
  </span>
);

const BranchesFact = ({ pr }: { pr: PullRequestDiff }) => (
  <span>
    <span className="muted">Branch</span> <code className="pr-branch">{pr.baseRefName}</code> <span aria-label="from">←</span> <code className="pr-branch">{pr.headRefName}</code>
  </span>
);

const FilesFact = ({ files }: { files: DiffFile[] }) => (
  <span>
    {files.length} {files.length === 1 ? "file" : "files"} changed <Counts f={{ add: files.reduce((n, f) => n + f.add, 0), del: files.reduce((n, f) => n + f.del, 0) }} />
  </span>
);

const OpenedFact = ({ pr }: { pr: PullRequestDiff }) => (
  <span>
    <span className="muted">Opened</span> <time dateTime={pr.createdAt}>{new Date(pr.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" })}</time>
    {pr.author && <span className="muted"> by</span>}
    {pr.author && ` ${who(pr.author)}`}
  </span>
);

// In the order the page shows them.
const FACTS: Fact[] = [
  { id: "repository", label: "Repository", show: (c) => {
      const repo = repoOf(c.pr);
      return repo ? <RepositoryFact repo={repo} /> : null;
    } },
  { id: "branches", label: "Branches", show: (c) => <BranchesFact pr={c.pr} /> },
  { id: "files", label: "Files changed", show: (c) => <FilesFact files={c.files} /> },
  { id: "opened", label: "Opened", show: (c) => <OpenedFact pr={c.pr} /> },
  { id: "tokens", label: "Tokens", show: (c) => (hasTokens(c.tokens) ? <TokensFact tokens={c.tokens} /> : null) },
  { id: "reviewers", label: "Reviewers", show: (c) => (c.pr.reviewers ? <ReviewersFact reviewers={c.pr.reviewers} /> : null) },
  { id: "agents", label: "Agents", row: true, show: (c) => (!c.closed && c.busy.length > 0 ? <BusyWorkers busy={c.busy} onWorker={c.onWorker} /> : null) },
  { id: "checks", label: "Checks", row: true, show: (c) => (showsChecks(c.pr.checks) ? <CheckRuns checks={c.pr.checks} /> : null) },
  { id: "commits", label: "Commits", row: true, show: (c) => (c.pr.commits && c.pr.commits.length > 0 ? <CommitList commits={c.pr.commits} onOpenPr={c.onOpenPr} /> : null) },
];

// The facts pinned for the pull request's state, in the row of facts and the rows below it, as the page always showed them.
function PinnedFacts({ facts, unpinned }: { facts: FactContext; unpinned: string[] }) {
  const shown = FACTS.filter((f) => !unpinned.includes(f.id)).map((f) => ({ ...f, node: f.show(facts) }));
  const inline = shown.filter((f) => !f.row && f.node);
  return (
    <div className="pr-meta">
      {inline.length > 0 && (
        <div className="pr-facts">
          {inline.map((f) => (
            <Fragment key={f.id}>{f.node}</Fragment>
          ))}
        </div>
      )}
      {shown.filter((f) => f.row).map((f) => <Fragment key={f.id}>{f.node}</Fragment>)}
    </div>
  );
}

// Unpinned fact ids, one list for open pull requests and one for merged and closed ones (src-tauri/src/commands/settings.rs).
type PrPins = { open_unpinned: string[]; closed_unpinned: string[] };

// The pins as saved; until they load, and if they cannot, every fact is pinned. A pin click shows at once and saves on its own.
function usePrPins() {
  const [pins, setPins] = useState<PrPins>({ open_unpinned: [], closed_unpinned: [] });
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    invoke<PrPins | undefined>("get_pr_pins").then((p) => p && setPins(p), () => {});
  }, []);
  const unpinned = (closed: boolean) => (closed ? pins.closed_unpinned : pins.open_unpinned);
  const set = (closed: boolean, id: string, pinned: boolean) => {
    const key = closed ? "closed_unpinned" : "open_unpinned";
    setPins((p) => ({ ...p, [key]: pinned ? p[key].filter((u) => u !== id) : [...p[key].filter((u) => u !== id), id] }));
    setError(null);
    invoke<PrPins | undefined>("set_pr_pins", { closed, id, pinned }).then(
      (p) => p && setPins(p),
      (e) => setError(`Could not save the pin: ${e}`),
    );
  };
  return { unpinned, set, error };
}

const InfoIcon = () => (
  <Icon>
    <circle cx="6" cy="6" r="4.8" />
    <path d="M6 5.4v3M6 3.6h0" />
  </Icon>
);

// A pushpin: filled when pinned, an outline when not.
const PinIcon = () => (
  <Icon className="pin-icon">
    <path className="pin-head" d="M4.2 1.5h3.6l-.5 3.2 1.9 2.1H2.8l1.9-2.1z" />
    <path d="M6 6.8v3.7" />
  </Icon>
);

// "Info", opening every fact on its own line with a pin button; a pinned fact also shows on the page. Escape or a click
// outside closes it.
function InfoDropdown({ facts, unpinned, onPin }: { facts: FactContext; unpinned: string[]; onPin: (id: string, pinned: boolean) => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useDismiss(open, () => setOpen(false), box);
  return (
    <span ref={box} className="pr-info">
      <button className="open" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        <InfoIcon /> Info
      </button>
      {open && (
        <ul className="pr-info-list" aria-label="Pull request info">
          {FACTS.map((f) => {
            const pinned = !unpinned.includes(f.id);
            return (
              <li key={f.id}>
                <button className={pinned ? "pin pinned" : "pin"} aria-pressed={pinned} aria-label={`Pin ${f.label}`} title={pinned ? "Pinned: shown on the page" : "Not pinned: shown only here"} onClick={() => onPin(f.id, !pinned)}>
                  <PinIcon />
                </button>
                <div className="pr-info-fact">{f.show(facts) ?? <span className="muted">{f.label}: none</span>}</div>
              </li>
            );
          })}
        </ul>
      )}
    </span>
  );
}

const hasTokens = (tokens: Tokens | string | null): tokens is Tokens => Array.isArray(tokens) && tokens.some((t) => t > 0);

function TokensFact({ tokens }: { tokens: Tokens }) {
  const n = new Intl.NumberFormat("en-US", { notation: "compact", maximumFractionDigits: 1 }).format;
  // Price weights as in `assistant_tokens` in src-tauri/src/usage.rs.
  const estimate = tokens[0] + 5 * tokens[1] + 0.1 * tokens[2] + 1.25 * tokens[3];
  return (
    <span
      className="pr-tokens"
      title={`${n(tokens.reduce((a, b) => a + b, 0))} tokens: ${["input", "output", "cache read", "cache write"].map((l, i) => `${n(tokens[i])} ${l}`).join(" · ")}\n\nTokens used by the Claude sessions that worked on this branch. The estimate weights each kind of token by its price against input: cache reads count a tenth, cache writes 1.25 times and output 5 times.`}
    >
      <span className="muted">Tokens</span> ~{n(estimate)} estimated
    </span>
  );
}

function ReviewersFact({ reviewers }: { reviewers: NonNullable<PullRequestDiff["reviewers"]> }) {
  if (reviewers.length === 0) return <span className="muted">No reviewers</span>;
  return (
    <span>
      <span className="muted">Reviewers</span>
      {reviewers.filter(who).map((r) => (
        <span key={who(r)} className="pr-reviewer">
          {who(r)} <span className="muted">{r.state ? r.state.toLowerCase().replace("_", " ") : "asked"}</span>
        </span>
      ))}
    </span>
  );
}

function BusyWorkers({ busy, onWorker }: { busy: ReturnType<typeof workOn>; onWorker: (id: number) => void }) {
  return (
    <>
      {busy.map((w) => (
        <div key={`worker-${w.item}`} className="muted busy-row">
          <button className="busy-icon" aria-label="Open the queue worker's log" title={w.name} onClick={() => onWorker(w.item)}>
            <AgentIcon number={w.number} name={w.agentName} />
          </button>
          {w.working ? (
            <span className="spinner" role="img" aria-label="Working" />
          ) : (
            <span className="hourglass" role="img" aria-label="Waiting">
              ⏳
            </span>
          )}
          {w.working && w.text && <span>{w.text}</span>}
        </div>
      ))}
    </>
  );
}

const showsChecks = (checks: PullRequestDiff["checks"]) => (checks.runs ?? []).some((r) => r.result !== "skipped") || checks.state === "failed";

// The check runs with the time they have taken, or which checks failed when GitHub lists no runs.
function CheckRuns({ checks }: { checks: PullRequestDiff["checks"] }) {
  const all = checks.runs ?? [];
  const running = all.some((r) => r.state === "running");
  const now = useNow(running);
  const runs = all.filter((r) => r.result !== "skipped");
  return (
    <>
      {runs.length > 0 && <CheckRunsRow runs={runs} elapsed={formatChecksElapsed(runs, running ? now : null)} />}
      {checks.state === "failed" && runs.length === 0 && (
        <div className="muted">
          <ChecksMark checks={checks} conflict={false} gap={false} /> Checks failed: {checks.failing.join(", ")}
        </div>
      )}
    </>
  );
}

function CheckRunsRow({ runs, elapsed }: { runs: Run[]; elapsed: string }) {
  return (
    <div className="muted busy-row checks-row">
      {elapsed && <span className="checks-timer">{elapsed}</span>}
      <span className="busy-icon" role="img" aria-label="GitHub checks" title="GitHub checks">
        <GitHubIcon />
      </span>
      {runs.map((r, i) => (
        <span key={`${i} ${r.name}`} className="check-run">
          <RunMark name={r.name} result={r.result ?? r.state} />
          {r.state === "running" ? r.step : r.name}
        </span>
      ))}
    </div>
  );
}

// Where a file's whole content comes from: the repository's folder, the pull request's head commit and its base branch,
// and the pull request's number, which a branch's file has none of.
type FileSource = { cwd: string; head: string; base: string; number?: number };

const isMarkdown = (path: string) => /\.(md|markdown)$/i.test(path);
const isImage = (path: string) => /\.(png|jpe?g|gif|webp)$/i.test(path);

// A set of file paths, as state, holding `initial` at first.
function usePathSet(initial: string[] = []) {
  const [paths, setPaths] = useState<ReadonlySet<string>>(() => new Set(initial));
  const add = (path: string) => setPaths((s) => new Set(s).add(path));
  const toggle = (path: string) =>
    setPaths((s) => {
      const next = new Set(s);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  return { has: (path: string) => paths.has(path), add, toggle };
}

// `documents`: the Markdown files switched to show as documents; switching one opens it. `open`: the files start open.
function DiffFiles({ files, source, open = false }: { files: DiffFile[]; source: FileSource; open?: boolean }) {
  const opened = usePathSet(open ? files.map((f) => f.path) : []);
  const documents = usePathSet();
  return (
    <>
      {files.length === 0 && <p className="muted diff-note">This pull request changes no files.</p>}
      {files.map((f) => (
        <DiffFileSection
          key={f.path}
          f={f}
          source={source}
          open={opened.has(f.path)}
          document={documents.has(f.path)}
          onToggle={() => opened.toggle(f.path)}
          onDocument={() => (documents.toggle(f.path), opened.add(f.path))}
        />
      ))}
    </>
  );
}

type DiffFileSectionProps = { f: DiffFile; source: FileSource; open: boolean; document: boolean; onToggle: () => void; onDocument: () => void };

function DiffFileSection({ f, source, open, document, onToggle, onDocument }: DiffFileSectionProps) {
  const switchable = canShowAsDocument(f);
  return (
    <section className="diff-file">
      <h3>
        <button aria-expanded={open} onClick={onToggle}>
          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
          <span className="label">{formatFileLabel(f)}</span>
          {f.status && <span className="status">{f.status}</span>}
          <Counts f={f} />
        </button>
        {switchable && <ViewSwitch document={document} onChange={onDocument} />}
      </h3>
      {open && <FileBody f={f} source={source} document={switchable && document} />}
    </section>
  );
}

// A deleted Markdown file has no document at the head commit, so it has no switch.
const canShowAsDocument = (f: DiffFile) => isMarkdown(f.path) && f.status !== "deleted" && !f.binary;

const formatFileLabel = (f: DiffFile) => (f.status === "renamed" ? `${f.from} → ${f.path}` : f.path);

function FileBody({ f, source, document }: { f: DiffFile; source: FileSource; document: boolean }) {
  return document ? <FileDocument source={source} path={f.path} /> : <FileChanges f={f} source={source} />;
}

// Switches a Markdown file between its changed lines (the code icon) and the document it renders to (the page icon).
function ViewSwitch({ document, onChange }: { document: boolean; onChange: () => void }) {
  return (
    <button className="view-switch" role="switch" aria-checked={document} aria-label="Show as document" title={document ? "Show the changed lines" : "Show the document"} onClick={onChange}>
      <span className="view-code">
        <CodeIcon />
      </span>
      <span className="view-document">
        <DocumentIcon />
      </span>
    </button>
  );
}

// A Markdown file rendered as it stands at the pull request's head commit, with its images and diagrams.
function FileDocument({ source, path }: { source: FileSource; path: string }) {
  const [file, setFile] = useState<{ text?: string; error?: string }>({});
  useEffect(() => {
    let live = true;
    setFile({});
    invoke<string>("pull_request_text", { cwd: source.cwd, reference: source.head, path }).then(
      (text) => live && setFile({ text }),
      (e) => live && setFile({ error: String(e) }),
    );
    return () => void (live = false);
  }, [source.cwd, source.head, path]);
  if (file.error !== undefined) return <p className="error diff-note">Could not load the document: {file.error}</p>;
  if (file.text === undefined) return <p className="muted diff-note">Loading…</p>;
  return (
    <div className="diff-document">
      <Markdown text={file.text} html cwd={source.cwd} file={{ reference: source.head, path }} />
    </div>
  );
}

function FileChanges({ f, source }: { f: DiffFile; source: FileSource }) {
  if (f.binary && isImage(f.path)) return <ImageChanges f={f} source={source} />;
  if (f.binary) return <p className="muted diff-note">Binary file, not shown.</p>;
  if (f.lines.length === 0 && f.left === 0) return <p className="muted diff-note">No changes to the text.</p>;
  // Keyed on the head commit, so a push drops lines loaded from the commit before.
  if (f.left > 0 && source.number !== undefined) return <CappedChanges key={source.head} f={f} source={source} number={source.number} />;
  return (
    <>
      {f.lines.length > 0 && <DiffBody f={f} />}
      {f.left > 0 && <p className="muted diff-note">{f.left} more lines not shown.</p>}
    </>
  );
}

// A file of the pull request's view drawn only in part (src-tauri/src/git.rs `parse_diff`'s caps), with a button that
// loads its whole diff (`pull_request_file_diff`) in place of the part. A file with no lines drawn is only mounted once
// opened, so it loads on mount, with a spinner in place of the button.
function CappedChanges({ f, source, number }: { f: DiffFile; source: FileSource; number: number }) {
  const [whole, setWhole] = useState<{ file: DiffFile | null } | { error: string } | "loading" | null>(null);
  const load = () => {
    setWhole("loading");
    invoke<{ file: DiffFile | null }>("pull_request_file_diff", { cwd: source.cwd, number, path: f.path }).then(setWhole, (e) => setWhole({ error: String(e) }));
  };
  const drawn = f.lines.length > 0;
  useEffect(() => {
    if (!drawn) load();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  if (whole && typeof whole === "object" && "file" in whole) {
    return whole.file ? <FileChanges f={whole.file} source={source} /> : <p className="muted diff-note">The pull request no longer changes this file.</p>;
  }
  const failed = whole && typeof whole === "object" ? whole.error : undefined;
  return (
    <>
      {drawn && <DiffBody f={f} />}
      <p className="diff-note diff-more">
        {!drawn && failed === undefined && <span className="spinner" role="status" aria-label="Loading diff" />}
        {drawn && (
          <button disabled={whole === "loading"} onClick={load}>
            {whole === "loading" ? "Loading…" : `Show ${plural(f.left, "more line", "more lines")}`}
          </button>
        )}
        {failed !== undefined && (
          <>
            <span className="error">Could not load the diff: {failed}</span>
            {!drawn && <button onClick={load}>Try again</button>}
          </>
        )}
      </p>
    </>
  );
}

// An image file as it was on the base branch and as it is at the head commit; an added file has no before, a deleted
// one no after, and only a changed one has captions.
function ImageChanges({ f, source }: { f: DiffFile; source: FileSource }) {
  const both = f.status !== "added" && f.status !== "deleted";
  return (
    <div className="diff-images">
      {f.status !== "added" && <ImageVersion caption={both ? "Before" : ""} cwd={source.cwd} reference={source.base} path={f.from} />}
      {f.status !== "deleted" && <ImageVersion caption={both ? "After" : ""} cwd={source.cwd} reference={source.head} path={f.path} />}
    </div>
  );
}

function ImageVersion({ caption, ...file }: { caption: string; cwd: string; reference: string; path: string }) {
  return (
    <figure>
      {caption && <figcaption className="muted">{caption}</figcaption>}
      <RepoImage {...file} alt={file.path} />
    </figure>
  );
}

// One file a branch changed, as src-tauri/src/git.rs `branch_file_diff` gives it: the name of the branch it is compared
// with, the commit at the branch's tip, and the file's diff, null if the branch no longer changes it.
type BranchFile = { base: string; head: string; file: DiffFile | null };

// The changes to `path` (renamed from `from`) on `branch` since it left its base branch, drawn open as a file of the
// pull request page.
function BranchFileDiff({ cwd, branch, path, from }: { cwd: string; branch: string; path: string; from?: string }) {
  const [answer, setAnswer] = useState<BranchFile | string | null>(null);
  useShowPane({ kind: "branch-diff", key: `${cwd}\n${branch}\n${from ?? ""}\n${path}`, name: `${baseName(path)} on ${branch}`, pane: null });
  useEffect(() => {
    let live = true;
    setAnswer(null);
    invoke<BranchFile>("branch_file_diff", { cwd, branch, path, from: from ?? null }).then(
      (a) => live && setAnswer(a),
      (e) => live && setAnswer(String(e)),
    );
    return () => void (live = false);
  }, [cwd, branch, path, from]);
  if (answer === null) return <p className="muted">Loading…</p>;
  if (typeof answer === "string") return <p className="error">{answer}</p>;
  return (
    <div className="pane">
      <div className="diff" tabIndex={0} aria-label={`Changes to ${path} on ${branch}`}>
        <header className="diff-head">
          <h2>
            {branch} compared with {answer.base}
          </h2>
        </header>
        {answer.file ? (
          <DiffFiles files={[answer.file]} source={{ cwd, head: answer.head, base: answer.base }} open />
        ) : (
          <p className="muted diff-note">This branch no longer changes {path}.</p>
        )}
      </div>
    </div>
  );
}

// In place of ChecksMark on a pull request merged into its parent's branch: two branches joining.
function MergedMark() {
  return (
    <svg className="mark merged" viewBox="0 0 12 12" role="img" aria-label="Merged" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
      <title>Merged into its parent pull request</title>
      <circle cx="3" cy="2.2" r="1.3" />
      <circle cx="3" cy="9.8" r="1.3" />
      <circle cx="9" cy="6" r="1.3" />
      <path d="M3 3.5v5M3 3.5c0 2.5 2.5 2.5 4.7 2.5" />
    </svg>
  );
}

// The path of the warning triangle, shown for a merge conflict and for failing checks.
const WARNING_PATH = "M6 1.5L11 10.5H1zM6 5v2.3M6 9h0";

// One 12-pixel stroked icon of the checks mark: green ("passed") or red ("failed"), with a name for screen readers and
// a tooltip.
function MarkIcon({ tone, label, tooltip, path }: { tone: "passed" | "failed"; label: string; tooltip: string; path: string }) {
  return (
    <svg className={`mark ${tone}`} viewBox="0 0 12 12" role="img" aria-label={label} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <title>{tooltip}</title>
      <path d={path} />
    </svg>
  );
}

function ConflictMark({ checks }: { checks: PullRequest["checks"] }) {
  const tooltip = checks.state === "failed" ? `Has conflicts. Checks failed: ${checks.failing.join(", ")}` : "Has conflicts";
  return <MarkIcon tone="failed" label="Has conflicts" tooltip={tooltip} path={WARNING_PATH} />;
}

function FailedChecksMark({ failing }: { failing: string[] }) {
  return <MarkIcon tone="failed" label="Checks failed" tooltip={`Checks failed: ${failing.join(", ")}`} path={WARNING_PATH} />;
}

function PassedChecksMark() {
  return <MarkIcon tone="passed" label="Checks passed" tooltip="Checks passed" path="M2 6.5l2.8 2.8L10 3" />;
}

// Checks passed, but GitHub blocks the merge: a padlock with a tick on it.
function BlockedMergeMark() {
  const label = "Checks passed. Merge blocked by a required review or branch rule";
  return <MarkIcon tone="passed" label={label} tooltip={label} path="M1.5 5.5h9v5.5h-9zM3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2M4 8.3l1.4 1.4L8 7" />;
}

function ChecksMark({ checks, conflict, gap, locked = false }: { checks: PullRequest["checks"]; conflict: boolean; gap: boolean; locked?: boolean }) {
  if (conflict) return <ConflictMark checks={checks} />;
  if (checks.state === "pending" || checks.state === "none") return gap ? <span className="mark" /> : null;
  if (checks.state !== "passed") return <FailedChecksMark failing={checks.failing} />;
  return locked ? <BlockedMergeMark /> : <PassedChecksMark />;
}

type RunResult = "running" | "passed" | "failed" | "skipped" | "cancelled";

// One check's mark on the pull request page, labelled with the check's name and result.
function RunMark({ name, result }: { name: string; result: RunResult }) {
  const label = `${name}: ${result}`;
  if (result === "running") return <span className="spinner" role="img" aria-label={label} title={label} />;
  const path = {
    passed: "M2 6.5l2.8 2.8L10 3",
    failed: "M6 1.5L11 10.5H1zM6 5v2.3M6 9h0",
    cancelled: "M3 3l6 6M9 3l-6 6",
    skipped: "M6 1.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M2.8 9.2l6.4-6.4",
  }[result];
  return (
    <svg className={`mark ${result}`} viewBox="0 0 12 12" role="img" aria-label={label} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <title>{label}</title>
      <path d={path} />
    </svg>
  );
}

// Asks what should change and hands it to `onSend`; `note` says where it goes.
function RequestDialog({
  project,
  draft,
  label,
  note,
  onSend,
  onSent,
  onClose,
}: {
  // Where the unsent text is saved: one per pull request or file of the project.
  project: string;
  draft: string;
  label: string;
  note: string;
  onSend: (instruction: string) => Promise<unknown>;
  onSent: () => void;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [text, setText] = useDraft(project, draft);
  const [sending, setSending] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const instruction = text.trim();

  // showModal focuses the textarea, the first control.
  useEffect(() => dialog.current?.showModal(), []);

  async function send() {
    if (!instruction || sending) return;
    setSending(true);
    try {
      await onSend(instruction);
      setText("");
      onSent();
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setSending(false);
    }
  }

  return (
    <dialog
      ref={dialog}
      className="connect settings request"
      aria-labelledby="request-title"
      onClose={onClose}
    >
      <h2 id="request-title">{label}</h2>
      <p className="muted">{note}</p>
      <DictatedTextarea aria-labelledby="request-title" value={text} readOnly={sending} onValue={setText} />
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button className="close" disabled={!instruction || sending} data-primary onClick={send}>
          {sending ? "Sending…" : "Send"}
        </button>
      </div>
    </dialog>
  );
}

export { BranchFileDiff, ChecksMark, DiffBody, DiffView, MergedMark, RequestDialog };
export type { DiffLine, PullRequestDiff };
