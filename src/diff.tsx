import { memo, useEffect, useMemo, useRef, useState } from "react";
import { invoke } from "./transport";
import { baseName, type Conflict, deklonkOn, openLink, plural, type PullRequest, QUEUE_LINK, queueConflicts, type QueueItem, useDraft, usePoll, useRefocus, workOn } from "./util";
import { AgentIcon, ExternalIcon, GitHubIcon, PullIcon } from "./icons";
import { highlight, lowlight, Markdown } from "./markdown";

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

// A commit's first message line and commit date; for a merge commit, the pull request behind the branch merged in, if any.
type Commit = { oid: string; message: string; date: string; pr: { number: number; title: string; url: string } | null };

// "N commits ▾", opening a list of the pull request's commits, oldest first. Escape or a click outside closes it.
function CommitList({ commits, onOpenPr }: { commits: Commit[]; onOpenPr: (number: number) => void }) {
  const [open, setOpen] = useState(false);
  const box = useRef<HTMLSpanElement>(null);
  useEffect(() => {
    if (!open) return;
    const escape = (e: globalThis.KeyboardEvent) => e.key === "Escape" && setOpen(false);
    const outside = (e: PointerEvent) => box.current?.contains(e.target as Node) || setOpen(false);
    document.addEventListener("keydown", escape);
    document.addEventListener("pointerdown", outside);
    return () => (document.removeEventListener("keydown", escape), document.removeEventListener("pointerdown", outside));
  }, [open]);
  return (
    <span ref={box} className="pr-commits">
      <button className="pr-commits-toggle" aria-expanded={open} onClick={() => setOpen((o) => !o)}>
        {plural(commits.length, "commit", "commits")} ▾
      </button>
      {open && (
        <ol className="pr-commits-list">
          {commits.map((c) => (
            <li key={c.oid}>
              <span className="pr-commit-message">{c.message}</span>
              <time className="muted" dateTime={c.date}>
                {new Date(c.date).toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}
              </time>
              {c.pr && (
                <a className="pr-commit-pr" href={c.pr.url} onClick={(e) => (e.preventDefault(), e.metaKey ? openLink(e.currentTarget.href) : (setOpen(false), onOpenPr(c.pr!.number)))}>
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
  const finish = (note: string) => {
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

type DiffViewProps = { project: string; cwd: string; number: number; workers: QueueItem[]; production: boolean; multi: boolean; onMerged: () => void; onOpenPr: (number: number) => void; onSent: () => void; onWorker: (id: number) => void };

// A pull request's diff, one column, refreshed every 30 seconds (5 while waiting to merge, so the checks stay current), with a
// button to squash-merge it, first updating its branch with the base branch if GitHub requires that.
// `cwd` is its repository's folder; `workers` are the queue's items with a worker, so a change goes to the one kept
// for this pull request; `multi` names the repository wherever the number is shown, for a project with several folders.
// `onWorker` opens a queue worker's agent log, as the Agents list does.
function DiffView(props: DiffViewProps) {
  const flow = useMergeFlow(props.cwd, props.number, props.onMerged);
  const { fetched, pr, refreshError } = usePullRequest(props.cwd, props.number, flow.merge === "waiting", flow.reload);
  usePendingMerge(flow, fetched);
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

// The loaded pull request: its heading, actions, facts, description and files. A merged or closed pull request (a child
// opened from its parent's commits) shows read-only, with no actions.
function PullRequestPage({ project, cwd, number, workers, production, multi, onOpenPr, onSent, onWorker, pr, flow, refreshError }: DiffViewProps & { pr: PullRequestDiff; flow: MergeFlow; refreshError: string | null }) {
  const ref = formatPrRef(cwd, number, multi);
  // Input, output, cache read and cache write tokens of the sessions that worked on the branch (src-tauri/src/usage.rs).
  const [tokens] = usePoll<Tokens>("pull_request_tokens", cwd, pr.headRefName !== "", 30000, undefined, pr.headRefName);
  const files = useKeptFiles(pr);
  const description = useDescription(pr.body, cwd);
  const [asking, setAsking] = useState(false);
  const requestButton = useRef<HTMLButtonElement>(null);
  const [openError, setOpenError] = useState<string | null>(null);
  const approval = useApproval(cwd, number);
  const buttons = useIdleButtons();
  const closed = pr.state !== "OPEN";
  const deklonk = deklonkOn(workers, pr.headRefName);
  const holder = findChecksHolder(workers, pr.headRefName);
  const request = makeRequestSender(cwd, number, pr, ref, holder);
  return (
    <div className="pane">
      <div className="diff" tabIndex={0} aria-label={`Changes in pull request ${ref}`}>
        <header className="diff-head pr-head">
          <PrHeading pr={pr} reference={ref} closed={closed} />
          <div className="actions">
            <MergeControls pr={pr} flow={flow} deklonk={deklonk} production={production} request={request} buttons={buttons} />
            {!closed && <ApproveButton pr={pr} approval={approval} />}
            <button
              className="open github"
              onClick={() => invoke("open_pull_request", { cwd, number }).then(() => setOpenError(null), (e) => setOpenError(String(e)))}
              aria-label="Open on GitHub"
              title="Open on GitHub"
            >
              <GitHubIcon />
              <ExternalIcon />
            </button>
            {!closed && (
              <button ref={requestButton} className="open" onClick={() => setAsking(true)}>
                Request changes
              </button>
            )}
          </div>
          <PrErrors errors={[flow.mergeError, approval.approveError, openError, refreshError && `Could not refresh this pull request: ${refreshError}`]} />
          <div className="pr-meta">
            <PrFacts pr={pr} files={files} tokens={tokens} onOpenPr={onOpenPr} />
            {!closed && <BusyWorkers busy={workOn(workers, pr.headRefName)} onWorker={onWorker} />}
            <CheckRuns checks={pr.checks} />
          </div>
        </header>
        {description && <div className="pr-description">{description}</div>}
        <DiffFiles files={files} />
      </div>
      {asking && (
        <RequestDialog
          project={project}
          draft={`request:${cwd}#${number}`}
          label={`What should change in pull request ${ref}?`}
          note={holder ? "Sent to the agent working on this pull request." : "Added to the front of the project's queue."}
          onSend={request}
          onSent={onSent}
          onClose={() => {
            setAsking(false);
            requestButton.current?.focus();
          }}
        />
      )}
    </div>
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

function PrHeading({ pr, reference, closed }: { pr: PullRequestDiff; reference: string; closed: boolean }) {
  return (
    <h2>
      {reference} {pr.title}
      {closed && <span className="pr-state muted"> {pr.state === "MERGED" ? "Merged" : "Closed"}</span>}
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

function PrFacts({ pr, files, tokens, onOpenPr }: { pr: PullRequestDiff; files: DiffFile[]; tokens: Tokens | string | null; onOpenPr: (number: number) => void }) {
  return (
    <div className="pr-facts">
      {pr.url.match(/^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\//)?.slice(1).map((repo) => (
        <span key={repo}>
          <span className="muted">Repository</span> {repo}
        </span>
      ))}
      <span>
        <span className="muted">Branch</span> <code className="pr-branch">{pr.baseRefName}</code> <span aria-label="from">←</span> <code className="pr-branch">{pr.headRefName}</code>
      </span>
      <span>
        {files.length} {files.length === 1 ? "file" : "files"} changed{" "}
        <Counts f={{ add: files.reduce((n, f) => n + f.add, 0), del: files.reduce((n, f) => n + f.del, 0) }} />
      </span>
      {pr.commits && pr.commits.length > 0 && <CommitList commits={pr.commits} onOpenPr={onOpenPr} />}
      <span>
        <span className="muted">Opened</span> <time dateTime={pr.createdAt}>{new Date(pr.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" })}</time>
        {pr.author && <span className="muted"> by</span>}
        {pr.author && ` ${who(pr.author)}`}
      </span>
      <TokensFact tokens={tokens} />
      <ReviewersFact reviewers={pr.reviewers} />
    </div>
  );
}

function TokensFact({ tokens }: { tokens: Tokens | string | null }) {
  if (!Array.isArray(tokens) || !tokens.some((t) => t > 0)) return null;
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

function ReviewersFact({ reviewers }: { reviewers: PullRequestDiff["reviewers"] }) {
  if (!reviewers) return null;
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
            <AgentIcon />
          </button>
          {w.working ? (
            <span className="spinner" role="img" aria-label="Working" />
          ) : (
            <span className="hourglass" role="img" aria-label="Waiting">
              ⏳
            </span>
          )}
          {w.text && <span>{w.text}</span>}
        </div>
      ))}
    </>
  );
}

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

function DiffFiles({ files }: { files: DiffFile[] }) {
  const [opened, setOpened] = useState<Set<string>>(() => new Set());
  const toggle = (path: string) =>
    setOpened((s) => {
      const next = new Set(s);
      if (!next.delete(path)) next.add(path);
      return next;
    });
  return (
    <>
      {files.length === 0 && <p className="muted diff-note">This pull request changes no files.</p>}
      {files.map((f) => (
        <DiffFileSection key={f.path} f={f} open={opened.has(f.path)} onToggle={() => toggle(f.path)} />
      ))}
    </>
  );
}

function DiffFileSection({ f, open, onToggle }: { f: DiffFile; open: boolean; onToggle: () => void }) {
  return (
    <section className="diff-file">
      <h3>
        <button aria-expanded={open} onClick={onToggle}>
          <span aria-hidden="true">{open ? "▾" : "▸"}</span>
          <span className="label">{f.status === "renamed" ? `${f.from} → ${f.path}` : f.path}</span>
          {f.status && <span className="status">{f.status}</span>}
          <Counts f={f} />
        </button>
      </h3>
      {open && <FileChanges f={f} />}
    </section>
  );
}

function FileChanges({ f }: { f: DiffFile }) {
  if (f.binary) return <p className="muted diff-note">Binary file, not shown.</p>;
  if (f.lines.length === 0 && f.left === 0) return <p className="muted diff-note">No changes to the text.</p>;
  return (
    <>
      {f.lines.length > 0 && <DiffBody f={f} />}
      {f.left > 0 && <p className="muted diff-note">{f.left} more lines not shown.</p>}
    </>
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

function ChecksMark({ checks, conflict, gap, locked = false }: { checks: PullRequest["checks"]; conflict: boolean; gap: boolean; locked?: boolean }) {
  if (conflict) {
    const label = checks.state === "failed" ? `Has conflicts. Checks failed: ${checks.failing.join(", ")}` : "Has conflicts";
    return (
      <svg className="mark failed" viewBox="0 0 12 12" role="img" aria-label="Has conflicts" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
        <title>{label}</title>
        <path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0" />
      </svg>
    );
  }
  if (checks.state === "pending" || checks.state === "none") return gap ? <span className="mark" /> : null;
  const passed = checks.state === "passed";
  const label = passed ? "Checks passed" : `Checks failed: ${checks.failing.join(", ")}`;
  const mark = (
    <svg
      className={passed ? "mark passed" : "mark failed"}
      viewBox="0 0 12 12"
      role="img"
      aria-label={passed ? "Checks passed" : "Checks failed"}
      fill="none"
      stroke="currentColor"
      strokeWidth="1.6"
      strokeLinecap="round"
      strokeLinejoin="round"
    >
      <title>{label}</title>
      {passed ? <path d="M2 6.5l2.8 2.8L10 3" /> : <path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0" />}
    </svg>
  );
  if (!(passed && locked)) return mark;
  const lockLabel = "Checks passed. Merge blocked by a required review or branch rule";
  return (
    <svg className="mark passed" viewBox="0 0 12 12" role="img" aria-label={lockLabel} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <title>{lockLabel}</title>
      <path d="M1.5 5.5h9v5.5h-9zM3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2M4 8.3l1.4 1.4L8 7" />
    </svg>
  );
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
      <textarea aria-labelledby="request-title" value={text} onChange={(e) => setText(e.target.value)} />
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

export { ChecksMark, DiffBody, DiffView, MergedMark, RequestDialog };
export type { DiffLine };
