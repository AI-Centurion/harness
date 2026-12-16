import { type ReactNode, type RefObject, useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore } from "react";
import { invoke, isRemote, shown, UNREACHABLE } from "./transport";
import { flushSync } from "react-dom";

type Project = {
  id: string;
  name: string;
  archived: boolean;
  created_at: string;
  updated_at: string;
  session_ids: string[];
  project_contexts: Folder[];
  // Files the user added under Important files, in the order added.
  files: string[];
  // Cloud sessions the app started, each with its folder and tmux session (they may have ended).
  cloud_sessions: Folder[];
  // The saved account its sessions start under while Automatic is off; null for the main login.
  account: string | null;
  // What `account` signs in to; "claude" for the main login.
  account_kind: AccountKind;
  // On Automatic: its own switch in the project menu if flipped, else the one in Settings.
  automatic: boolean;
  // Its workers start with the Production rules; the 💪 on the project heading.
  production: boolean;
  // Dependabot's open pull requests count among the ones that concern the user: listed and counted when ready.
  dependabot_prs: boolean;
  // Folder paths whose own choice overrides `dependabot_prs` for that repository.
  dependabot_overrides: Record<string, boolean>;
  // Its estimated percent of its Claude account's 5-hour and weekly limits; null when it has used none.
  usage: [number, number] | null;
  // Items waiting in its queue: triaging or queued.
  queue: number;
  // Its queue is paused: no new item starts. The sidebar shows a pause icon before its name.
  paused: boolean;
  // It is below the agent work line in the sidebar: none of its items start.
  below_line: boolean;
};

// A saved account signs in to Claude with a token, or to DeepSeek with an API key.
type AccountKind = "claude" | "deepseek";
type Account = { name: string; kind: AccountKind };

// Whether Dependabot's pull requests in the repository at `cwd` count: that folder's override, else the project's switch.
const showsDependabot = (p: Project, cwd: string) => p.dependabot_overrides[cwd] ?? p.dependabot_prs;

// A folder added to a project, with the tmux session an older version of the app last started in it (it may have ended).
type Folder = { path: string; tmux_session: string | null };

// A Claude Code session on this computer with Remote Control on, or one of the app's cloud sessions.
type Session = {
  pid: number;
  // Null for a cloud session, which runs without Remote Control.
  bridgeSessionId: string | null;
  name: string | null;
  cwd: string;
  working: boolean;
  // Waiting on the user: an unanswered AskUserQuestion, or an idle reply ending in a question.
  asking: boolean;
  asked?: Asked | null;
  // Why it has stopped until the user acts (a question, a prompt or a failed turn); null while it works or is done.
  blocked?: string | null;
  sessionId: string | null;
  // The tmux session Claude Code runs in, or null when it is not inside tmux.
  tmuxSession: string | null;
  // Claude Code's own tmux pane (`%<number>`), where "Request changes" types; null outside tmux.
  tmuxPane: string | null;
  fable: boolean;
  cold?: Cold | null;
  // The addresses of what it left running in the background for you to look at (sessions.rs `BackgroundTasks`).
  previews: string[];
};

// Set when a session has been idle longer than its prompt cache lasts (an hour) with more than 100,000 tokens of
// context: its next message re-sends all of them at the price of writing the cache again.
type Cold = { minutes: number; tokens: number };

// An unanswered AskUserQuestion (sessions.rs `Asked`): when it was asked, and its questions with their choices.
// `screen`: a dialog Claude Code shows in its terminal instead, with one question and no time.
type Asked = {
  time: string;
  questions: { question: string; header: string; options: { label: string; description: string }[]; multiSelect: boolean }[];
  screen?: boolean;
};

// A line under a project: the project itself (`project`), which holds its folders, workers and pull requests; a
// session an older version of the app started in one of its folders (`old`), while it runs; a running cloud session
// (`cloud`), or a hand-linked session. `tmux` is the tmux session its terminal attaches to, if one is running. `cwds`
// are the folders whose pull requests stand for the row.
type Row = { key: string; project?: true; old?: Folder; cloud?: Folder; session?: Session; tmux: string | null; cwds: string[] };

// What the main area shows: a row (by its key), or one of
// the pull requests of the repository at the folder `cwd` by number, or one of the Markdown files
// of the folder `cwd`. `file` is an important file's absolute path and `label` its row label.
// `tree`: `file` was picked in a file tree in the session panel, so it is read with read_file, not read_markdown.
// `metrics`: the selected project's Metrics, shown in place of the queue.
// `branch`: `file` is a path a branch of the repository at `cwd` changed, renamed from `from`; its diff is shown.
type View = { session: string; pr?: number; cwd?: string; file?: string; tree?: boolean; branch?: string; from?: string; artifact?: string; label?: string; metrics?: boolean };
// A view read back from storage; a pull request or file saved by an older version, without its folder, is dropped.
export const readView = (v: any): View | null =>
  typeof v?.session === "string" && ((v.pr === undefined && v.file === undefined) || typeof v.cwd === "string") ? v : null;

const baseName = (path: string) => path.split("/").pop() || path;

// An xterm in `el` that refits whenever `el` changes size, including when it is unhidden.
// The address agents write a queue item's number as (queue.rs QUEUE_LINK); http(s), since xterm drops other schemes.
const QUEUE_LINK = "https://harness.invalid/queue/";
const QUEUE_LINK_EVENT = "harness-queue-link";
// A GitHub pull request's address; [1] is the repository ("owner/name"), [2] the number.
const PR_LINK = /^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\/(\d+)(?:[/?#]|$)/;
const PR_LINK_EVENT = "harness-pr-link";
// A link clicked outside App: a queue item link goes to App, which opens the item's brief; a pull request link goes to
// App, which opens it in the pull request view when a folder here is a checkout of its repository; anything else, or
// any link with `browser` (a Cmd-click), opens in the browser.
function openLink(url: string, browser = false) {
  if (!browser && url.startsWith(QUEUE_LINK)) dispatchEvent(new CustomEvent(QUEUE_LINK_EVENT, { detail: url }));
  else if (!browser && PR_LINK.test(url)) dispatchEvent(new CustomEvent(PR_LINK_EVENT, { detail: url }));
  else invoke("open_url", { url }).catch(() => {});
}

// What `setup_check` returns: each thing Harness needs on the Mac, and whether some of it was installed after the app
// started, so the app can run it only after a restart.
type SetupCheck = { items: { name: string; found: boolean }[]; restart: boolean };

// The scroll position of `el`, kept in localStorage under `key` so a reload puts it back: set once per key, on the first
// render where `ready` (its content has loaded). With `follow` (a list that keeps its end in view while `follow` is
// true), a list scrolled to the end saves nothing, so it follows the end again after the reload.
function useSavedScroll(el: RefObject<HTMLElement | null>, key: string, ready: boolean, follow?: { current: boolean }) {
  const restored = useRef<string | null>(null);
  useLayoutEffect(() => {
    if (!ready || restored.current === key || !el.current) return;
    restored.current = key;
    const top = Number(localStorage.getItem(key));
    if (!top) return;
    el.current.scrollTop = top;
    if (follow) follow.current = false;
  }, [key, ready]);
  useEffect(() => {
    const e = el.current;
    if (!e) return;
    const save = () => {
      // Not before the restore: content loading or swapped for another key's would save a clamped position over it.
      if (restored.current !== key) return;
      try {
        if (follow && e.scrollHeight - e.scrollTop - e.clientHeight < 8) localStorage.removeItem(key);
        else localStorage.setItem(key, String(e.scrollTop));
      } catch {}
    };
    e.addEventListener("scroll", save, { passive: true });
    return () => e.removeEventListener("scroll", save);
  }, [key]);
}

// `box`: the message field, given the focus back once images are added, so the user goes on typing.
// Text typed in a box, saved in the project's state under `draft:<key>` until sent, so a restart or another device
// opening the project shows it. Without a project (the assistant) it is kept only while the box is open.
function useDraft(project: string | null, key: string): [string, (text: string) => void] {
  const [draft, setDraft] = useState({ key, text: "" });
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => {
    if (!project) return;
    let live = true;
    invoke<Record<string, unknown>>("get_project_state", { id: project })
      .then((s) => {
        const t = s[`draft:${key}`];
        // Text typed before the saved draft arrived is kept.
        if (live && typeof t === "string") setDraft((d) => (d.key === key && d.text ? d : { key, text: t }));
      })
      .catch(() => {});
    return () => void (live = false);
  }, [project, key]);
  // A component that stays mounted while its key changes shows the new key's draft once it loads.
  const text = draft.key === key ? draft.text : "";
  const setText = (t: string) => {
    setDraft({ key, text: t });
    if (!project) return;
    window.clearTimeout(timer.current);
    const save = () => invoke("save_project_state", { id: project, state: { [`draft:${key}`]: t || null } }).catch(() => {});
    // Typing saves once it pauses; clearing the box after a send saves at once.
    if (t) timer.current = window.setTimeout(save, 500);
    else save();
  };
  return [text, setText];
}

// Keys of what can turn blue: a session row, a queue item, a queue worker's row under Agents (`row` is a Row's key).
// `soleTarget` in App reads the session, item and worker keys back by splitting on the newlines.
const unreadKey = {
  session: (row: string) => `s\n${row}`,
  item: (id: number) => `q\n${id}`,
  worker: (id: number) => `w\n${id}`,
};

type Repo = { worktrees: { path: string; branch: string | null }[]; branches: { name: string }[] };

// The live deklonk item the pull request on `branch` waits for before it may merge: the one its ticket spawned
// (queue.rs `list_all`), or one that cleans it (queue.rs `busy_branches`).
const deklonkOn = (workers: QueueItem[], branch: string) =>
  workers.find((i) => i.branch === branch && i.deklonk)?.deklonk ??
  workers.find((i) => i.kind === "deklonk" && i.merged_prs.some((p) => p.branch === branch))?.id ??
  null;

// One row for each queue worker working on a pull request's branch: who (`item` is its item id) and `text`, what it is doing.
// "checks" too: once its pull request opens, the worker is kept on it while the checks run, as the Agents list shows.
type Work = { name: string; text: string; item: number; working: boolean; number?: number; agentName?: string | null };
const workOn = (workers: QueueItem[], branch: string): Work[] =>
  workers
    .filter((i) => ["working", "checks"].includes(i.state) && i.branch === branch && i.worker_pane)
    .map((i) => ({ name: itemTitle(i), text: i.step ?? "", item: i.id, working: !!i.agent_working, number: i.agent_number ?? undefined, agentName: i.agent_name }));

// Each repository's working trees as the open session panel last polled them, so the project's ready count can tell
// which pull requests are on a working tree without polling git a second time.
let worktreesOf: Record<string, Repo["worktrees"]> = {};
function setWorktrees(cwd: string, worktrees: Repo["worktrees"]) {
  worktreesOf = { ...worktreesOf, [cwd]: worktrees };
}
type PullRequest = {
  number: number;
  title: string;
  headRefName: string;
  // Missing from lists stored by an older version of the app.
  baseRefName?: string;
  // Both missing from lists stored by an older version of the app.
  headRefOid?: string;
  // Whether I opened it.
  mine?: boolean;
  url: string;
  // OPEN, or MERGED for one merged into the branch of a listed open pull request; missing from older lists.
  state?: string;
  // `running` names every check still running, even when `state` is "failed"; missing from lists
  // stored by an older version of the app.
  checks: { state: "pending" | "passed" | "failed" | "none"; failing: string[]; running?: string[] };
  // Missing from lists stored by an older version of the app; counted as involved until the first fetch.
  involved?: boolean;
  // Whether Dependabot opened it; missing from lists stored by an older version of the app.
  dependabot?: boolean;
  // Whether a review is asked of me or I have reviewed it; missing like `involved`, then no icon shows.
  reviewer?: boolean;
  // Whether a review is asked of someone but me and not given yet; missing from older lists.
  awaitingReview?: boolean;
  // Both missing from lists stored by an older version of the app. mergeable: MERGEABLE, CONFLICTING or UNKNOWN.
  isDraft?: boolean;
  mergeable?: string;
  // BLOCKED once checks pass means a required review or branch rule; missing from older lists.
  mergeStateStatus?: string;
  // Set by the backend from the queue as it was at the fetch (queue.rs `ready_to_merge`); missing from lists stored by
  // an older version of the app, which count as not ready until the next fetch.
  readyToMerge?: boolean;
  // The paths it changes, at most 100; missing from merged ones and from lists stored by an older version of the app.
  files?: string[];
};

// Calls `cmd` for `cwd` now, then again `ms` after each answer while `open`, so calls never overlap
// and answer in order. Holds null until the first answer, then the result or the error message;
// keeps the last answer while closed, so the panel slides shut and reopens with it.
// Also returns how many calls have started and whether one is in flight, for a heading.
function usePoll<T>(cmd: string, cwd: string, open: boolean, ms: number, number?: number, path?: string, reload = 0, id?: string) {
  const [result, setResult] = useState<T | string | null>(null);
  const [fetches, setFetches] = useState(0);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    if (!open) return;
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () => {
      setFetches((n) => n + 1);
      setBusy(true);
      shown()
        .then(() => invoke<T>(cmd, { cwd, number, path, id }))
        // The phone lost the Mac: keep the last answer, as the bar at the top says so.
        .then((r) => !stopped && setResult(r), (e) => !stopped && e !== UNREACHABLE && setResult(String(e)))
        .then(() => {
          if (stopped) return;
          setBusy(false);
          timer = setTimeout(load, ms);
        });
    };
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
      setBusy(false);
    };
  }, [cmd, cwd, open, ms, number, path, reload, id]);
  return [result, fetches, busy] as const;
}

// Panel groups whose contents are hidden, as `<project id>/<group name>`, shared by every session panel of
// the project. `<project id>/` marks a project whose groups were set up (see seedCollapsed), and "/" that
// the plain names an older version kept for every project were copied to each project.
// Kept only in the database's settings table, so the Mac's window and the phone show the same groups shut.
let collapsed: string[] = [];
const collapsedListeners = new Set<() => void>();
// The last failed load or save, shown above the project list until the next save works.
let collapsedError: string | null = null;
function setCollapsedError(e: string | null) {
  collapsedError = e;
  collapsedListeners.forEach((l) => l());
}
function setCollapsed(next: string[]) {
  collapsed = next;
  collapsedListeners.forEach((l) => l());
}
function saveCollapsed() {
  invoke("save_collapsed_groups", { groups: collapsed }).then(
    () => collapsedError && setCollapsedError(null),
    (e) => setCollapsedError(`Could not save which groups are collapsed: ${e}`),
  );
}
const collapsedReady = invoke<string[] | null>("get_collapsed_groups").then(
  (saved) => {
    // Older versions named the Agents group "Sub-agents" and Project context "Contexts"; the next save stores the new names.
    if (saved) setCollapsed(saved.map((n) => n.replace(/(^|\/)Sub-agents$/, "$1Agents").replace(/(^|\/)Contexts$/, "$1Project context")));
    return true;
  },
  (e) => {
    setCollapsedError(`Could not load which groups are collapsed: ${e}`);
    return false;
  },
);
// Waits for the database's list, so a click before it answers cannot save a list missing the saved entries.
async function toggleCollapsed(name: string) {
  if (!(await collapsedReady)) return;
  const change = () => setCollapsed(collapsed.includes(name) ? collapsed.filter((n) => n !== name) : [...collapsed, name]);
  // Working tree rows move between their group and their agents; the shared view-transition-name animates the move.
  if (name.endsWith("/Working trees") && document.startViewTransition) document.startViewTransition(() => flushSync(change));
  else change();
  saveCollapsed();
}
// A new project shows its Pull requests, Agents and Project context; its other groups start collapsed.
const NEW_PROJECT_SHUT = ["Important files", "Artifacts", "Branches", "Working trees"];
// Sets up the groups of projects not seen before: the first time, every project keeps the names an older version
// shared between projects; after that, a project is new and gets NEW_PROJECT_SHUT.
// shortcut: a deleted project's entries stay (a few dozen bytes each); prune them if that grows.
async function seedCollapsed(ids: string[]) {
  if (!(await collapsedReady)) return;
  const migrated = collapsed.includes("/");
  const fresh = ids.filter((id) => !collapsed.includes(`${id}/`));
  if (migrated && !fresh.length) return;
  const names = migrated
    ? NEW_PROJECT_SHUT
    : collapsed.filter((n) => !n.includes("/")).map((n) => (n === "Folders" ? "Project context" : n));
  setCollapsed([
    ...collapsed.filter((n) => n.includes("/")),
    ...(migrated ? [] : ["/"]),
    ...fresh.flatMap((id) => [`${id}/`, ...names.map((n) => `${id}/${n}`)]),
  ]);
  saveCollapsed();
}
function subscribeCollapsed(l: () => void) {
  collapsedListeners.add(l);
  return () => collapsedListeners.delete(l);
}

// The last pull request list per folder, so a panel shows it at once, also after a restart.
// Stored lists of another shape (an older version of the app) are dropped, as is unreadable data.
// shortcut: a folder that no longer exists keeps its entry (a few hundred bytes); prune if that grows.
const PR_CACHE_KEY = "pullRequests";
const prCache = new Map<string, PullRequest[]>(
  (() => {
    try {
      const v = JSON.parse(localStorage.getItem(PR_CACHE_KEY) ?? "{}");
      const ok = (p: any) => typeof p?.number === "number" && typeof p.checks?.state === "string" && Array.isArray(p.checks.failing);
      return Object.entries(v ?? {}).filter((e): e is [string, PullRequest[]] => Array.isArray(e[1]) && e[1].every(ok));
    } catch {
      return [];
    }
  })(),
);

// When each folder's list in `prCache` was stored in this run of the app (Date.now()); none for a list read at start-up.
const prCacheAt = new Map<string, number>();

// Stores `prs` as `cwd`'s list, now, and saves the cache.
function cachePrs(cwd: string, prs: PullRequest[]) {
  prCache.set(cwd, prs);
  prCacheAt.set(cwd, Date.now());
  try {
    localStorage.setItem(PR_CACHE_KEY, JSON.stringify(Object.fromEntries(prCache)));
  } catch {}
}

// Sent with `{cwd, number}` when Harness has merged a pull request, so the sidebar's sweep drops it too.
const PR_MERGED_EVENT = "harness-pr-merged";

// Drops pull request `number`, which Harness has just merged, from `cwd`'s lists, so no project's count waits for the
// next poll or sweep to drop it.
function forgetMergedPr(cwd: string, number: number) {
  const list = prCache.get(cwd);
  if (list) cachePrs(cwd, list.filter((p) => p.number !== number));
  dispatchEvent(new CustomEvent(PR_MERGED_EVENT, { detail: { cwd, number } }));
}

// The open pull requests a merge's clean-up found in conflict with their base branch (git.rs `update_open`); the others
// it updated itself.
type Conflict = { number: number; title: string; headRefName: string; baseRefName: string };

// An error from outside the queue column, such as a fix the app queues on its own, for the queue's error line
// (useQueueState listens).
const QUEUE_ERROR_EVENT = "harness-queue-error";
const reportQueueError = (message: string) => dispatchEvent(new CustomEvent(QUEUE_ERROR_EVENT, { detail: message }));

// What a fix item works on: the pull request `number` (title `title`, branch `branch`) in the checkout at `cwd`, and
// for failed checks the names of the checks that failed.
type FixTarget = { cwd: string; number: number; title: string; branch: string; note: string };

// Adds an item at the front of the queue that fixes `kind` ("checks" or "conflict") on a pull request, with no button
// to show its progress: a failure shows in the queue's error line, and the next poll or merge tries again.
const queueFix = (kind: "checks" | "conflict", target: FixTarget) =>
  void invoke("add_finishing_item", { ...target, kind }).catch((e) =>
    reportQueueError(`The ${kind === "checks" ? "failed checks" : "conflict"} on #${target.number} could not be queued for fixing: ${e}`),
  );

// An item at the front of the queue for each conflicting pull request, to merge the base branch in and resolve it.
const queueConflicts = (cwd: string, conflicts: Conflict[] | undefined) => {
  for (const c of conflicts ?? []) queueFix("conflict", { cwd, number: c.number, title: c.title, branch: c.headRefName, note: "" });
};

// The idle sessions of the last sessions poll, by pane, so every send button can warn without new props.
let coldPanes = new Map<string, Cold>();
function noteCold(sessions: Session[]) {
  coldPanes = new Map(
    sessions.flatMap((s) => (s.tmuxPane && s.cold ? [[s.tmuxPane, s.cold] as const] : [])),
  );
}
function coldNote({ minutes, tokens }: Cold) {
  const idle = minutes < 48 * 60 ? `${Math.floor(minutes / 60)} h` : `${Math.floor(minutes / (24 * 60))} days`;
  return `Idle ${idle}; the next message re-sends about ${(Math.round(tokens / 10000) * 10000).toLocaleString("en-US")} tokens.`;
}
// The warning before a send to an idle session with a large context, shown by ColdDialog; one at a time.
let coldAsk: { id: number; cold: Cold; answer: (send: boolean) => void } | null = null;
let coldAsks = 0;
const coldListeners = new Set<() => void>();
// Resolves true to send: at once when the pane is not idle, else once the user chooses.
function confirmCold(pane: string | null | undefined): Promise<boolean> {
  const cold = pane ? coldPanes.get(pane) : undefined;
  if (!cold) return Promise.resolve(true);
  coldAsk?.answer(false);
  return new Promise((resolve) => {
    coldAsk = {
      id: ++coldAsks,
      cold,
      answer: (send) => {
        coldAsk = null;
        coldListeners.forEach((l) => l());
        resolve(send);
      },
    };
    coldListeners.forEach((l) => l());
  });
}


function useRefocus() {
  const armed = useRef(false);
  return {
    arm: () => {
      armed.current = true;
    },
    ref: (el: HTMLElement | null) => {
      if (el && armed.current) {
        armed.current = false;
        // Only when focus was lost with the closed field, not when a click moved it somewhere else.
        if (!document.activeElement || document.activeElement === document.body) el.focus();
      }
    },
  };
}

// A kind of agent Harness starts (see personas.rs). tools: comma-separated, empty for all. role: empty for an agent type
// queue workers and conversations run as; otherwise the Harness agent it is (triager, context-mapper, judge, assistant).
type Persona = { name: string; description: string; model: string; tools: string; body: string; role: string };

// The personas a queue item or a conversation can run as: all but Harness's own agents.
const workPersonas = (all: Persona[]) => all.filter((p) => !p.role);

const MODELS = ["fable", "opus", "sonnet", "haiku"];

const plural = (n: number, one: string, many: string) => `${n} ${n === 1 ? one : many}`;

// An item of a project's queue (queue.rs): the user's text and images, and the brief its triager wrote.
type QueueItem = {
  id: number;
  project_id: string;
  // "hold": the user is writing what to change; "failed": the triager stopped, `error` says why;
  // "working": a worker (its own Claude Code in tmux pane `worker_pane`) is doing the brief;
  // "work_failed": its worker failed to start or stopped without a report too often, `error` says why;
  // "stopped": the user ended its worker; "checks": its pull request is open and its worker is kept while the checks run;
  // "review": its pull request is open and its checks passed; its worker is closed, and it waits for the merge;
  // "talking": a conversation from the Chat button, never in the queue;
  // "proposed": a conversation proposed it, and nothing happens until the user adds or discards it;
  // "clarify": the triager found it unclear (questions in `clarify`), or a worker reported "brief wrong" (`clarify` empty,
  // report in `worker_report`); nothing starts until a conversation with the user settles it.
  state: "triaging" | "clarify" | "queued" | "hold" | "failed" | "working" | "checks" | "review" | "work_failed" | "stopped" | "talking" | "proposed";
  text: string;
  images: string[];
  // The triager's questions while in "clarify"; empty otherwise.
  clarify: Asked["questions"];
  // The triager's short name, like "add per-day charts"; its branch is made from it. Null for items triaged before it.
  name: string | null;
  description: string | null;
  persona: string | null;
  model: string | null;
  model_reason: string | null;
  // The triager judged its pull request safe to merge without a person reading it once deklonked and green, and why.
  // Shown as a 🔥; nothing merges on it yet.
  automerge: boolean;
  automerge_reason: string | null;
  size: string | null;
  // For a queued item: the running items whose briefs change the same part of a file (queue.rs `fill_overlaps`).
  overlaps: number[];
  note: string | null;
  error: string | null;
  updated_at: string;
  // While triaging, what the triager is doing; while a worker or conversation runs, its newest tool call's description.
  step: string | null;
  // A queued item whose worker Do it now is starting: shown under Working until the worker runs or waits for a tree.
  starting: boolean;
  // While a worker or conversation runs: whether its agent is mid-turn, and whether its last turn asks the user something.
  agent_working: boolean;
  agent_asking: boolean;
  // Why its agent has stopped until the user acts: a question, a prompt, a usage limit Harness cannot move it off, or
  // another failed turn. Null otherwise.
  agent_blocked: string | null;
  // Its unanswered AskUserQuestion, for the agent pane's question card.
  agent_asked: Asked | null;
  // The tokens its context holds, from its last turn.
  agent_tokens: number | null;
  // The size of its context window in tokens, as Claude Code last reported it; null until it has.
  agent_context_window: number | null;
  // The addresses of what its agent left running in the background for you to look at (sessions.rs `BackgroundTasks`).
  agent_previews: string[];
  worker_pane: string | null;
  // While its worker's pane runs, the worker's number, shown on its robot; null otherwise and for conversations.
  agent_number?: number | null;
  // Its agent's name, given when its first agent starts and kept for good (names.rs); shown in its robot's tooltip.
  agent_name?: string | null;
  // How its agent runs now, `json` (without a terminal) or `terminal`, and its JSON agent's folder, kept while it
  // runs in a terminal; null when nothing runs.
  agent_kind: string | null;
  agent_folder: string | null;
  worker_session_id: string | null;
  branch: string | null;
  worktree: string | null;
  // What the last worker wrote when it stopped without finishing, until the triager rewrites the brief.
  worker_report: string | null;
  // The item's pull request, while its checks run.
  pr_number: number | null;
  pr_url: string | null;
  pr_folder: string | null;
  // From the triager; null for items triaged before it said.
  category: "bug" | "feature" | "chore" | null;
  // The first line of the conversation that added the item without the user (a cleanup chore); null for the rest.
  added_by: string | null;
  // Starts only from 3 am, once no other item waits or runs in any project (queue.rs `to_start`).
  overnight: boolean;
  // Paused by the user: does not start until resumed; items below it still start (queue.rs `to_start`).
  paused: boolean;
  created_at: string;
  kind: string | null;
  // The pull requests a conflict item resolves, or the one a deklonk item cleans.
  merged_prs: { number: number; branch: string }[];
  // The live deklonk item this item's pull request waits for before it may merge (queue.rs `list_all`).
  deklonk: number | null;
  // When it left the queue (finished, failed or discarded); null while it is live.
  archived_at: string | null;
  // Whether the user discarded it.
  deleted: boolean;
  // The project's quality mode when it was archived.
  mode: "production" | "prototype" | null;
  // The first item of the chain that spawned it (its own id if nothing did), the item that spawned it, whether
  // that item had opened its pull request then, and how it was spawned (db.rs `set_spawn`).
  group_id: number | null;
  parent_id: number | null;
  spawn_type: "before_pr" | "follow_up" | null;
  spawn_kind: string | null;
  // Why it waits for a working tree ("all 4 are in use: …" or "the disk is too full: …"), and since when (Unix
  // seconds); null while it does not wait (git.rs `take_slot`).
  waiting: string | null;
  waiting_since: number | null;
};

// The judge's verdict on an open pull request at head commit `head` (queue.rs `judge_prs`); `yes` merges it by itself.
type Verdict = { folder: string; number: number; head: string; yes: boolean; reason: string };

// The judge's verdicts, read every 5 s while the component that asks is shown.
function useVerdicts() {
  const [verdicts, setVerdicts] = useState<Verdict[]>([]);
  useEffect(() => {
    let stopped = false;
    let timer: ReturnType<typeof setTimeout>;
    const load = () =>
      shown()
        .then(() => invoke<Verdict[]>("pr_verdicts"))
        .then((r) => !stopped && setVerdicts(r), () => {})
        .then(() => {
          if (!stopped) timer = setTimeout(load, 5000);
        });
    load();
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, []);
  return verdicts;
}

// A working queue item as the Agents panel lists it: `label` names its project.
type Worker = QueueItem & { label: string };

// What a row and the brief's heading call an item: the triager's description, else the start of the user's text.
// An item whose worker runs: working, or kept while its pull request's checks run.
const hasWorker = (i: QueueItem) => i.state === "working" || i.state === "checks";

const itemTitle = (i: QueueItem) => i.description || i.text.split("\n")[0] || "Images only";

type QueueCall = (cmd: string, args: Record<string, unknown>) => Promise<boolean>;

// The commands running on the queue: on each item, by its id, and whether one runs on the project itself.
type QueueBusy = { items: ReadonlyMap<number, string>; project: boolean };

// The limits that keep a project's queued items from starting (queue.rs `FullLimits`), each as [in use, allowed]; null
// for one with room.
type FullLimits = { agents: [number, number] | null; wip: [number, number] | null; trees: [number, number] | null };

// An archived item's times in seconds and the user's actions on it, from its events (db.rs `times`).
type Times = {
  total: number;
  queued: number;
  working: number;
  waiting: number;
  conflict: number;
  questions: number[];
  checks: number;
  checks_runs: number;
  checks_failed: number;
  fixing: number;
  touches: Record<string, number>;
};
// `spawned`: on a group's first item, how many items the group spawned before its pull request and after it.
// `usage`: tokens and time mid-turn summed over its triager, worker and conversation sessions (db.rs `item_usage`).
type Usage = { models: string[]; input: number; output: number; cache_read: number; cache_write: number; agent_secs: number; sessions: number };
// An archived item a queue item link points at, and whether it was discarded.
type ArchiveTarget = { id: number; deleted: boolean };

// `times_line`, `usage_line`: the item's times and usage as the archive shows them; `group_times_line`, `group_usage_line`:
// on a group's first item, the same for the group's items added together (db.rs `times_line`, `usage_line`).
type ArchivedItem = QueueItem & {
  times: Times;
  spawned: { before_pr?: number; follow_up?: number };
  usage: Usage;
  times_line: string;
  usage_line: string;
  group_times_line?: string;
  group_usage_line?: string;
};

type ToolCount = { tool: string; program: string; calls: number; items: number };

// The phone layout (see styles.css) shows the main area full-screen, with the sidebar as a drawer over it.
const phoneLayout = matchMedia("(max-width: 700px)");

// How much of a dragged dialog stays inside the window, in pixels, so its heading can always be grabbed again.
const DIALOG_KEEP = 48;

// A press on an open dialog's heading (its `h2`), or on its top edge above it, moves the dialog with the pointer, by
// its `translate`, until let go; closing it puts it back in the middle. Not the full-window image (`dialog.zoom`), the
// full-screen "Can't connect" pages (`.offline`), or the phone layout, where a dialog is about as wide as the screen.
function dragDialog(e: PointerEvent) {
  const t = e.target;
  if (e.button !== 0 || phoneLayout.matches || !(t instanceof Element)) return;
  const d = t.closest("dialog");
  if (!d?.open || d.matches(".zoom, .offline")) return;
  const box = d.getBoundingClientRect();
  const onHeading = !!t.closest("dialog > h2") && !t.closest("button, a, input, select, textarea");
  if (!onHeading && !(t === d && e.clientY - box.top < parseFloat(getComputedStyle(d).paddingTop))) return;
  e.preventDefault();
  const [x0, y0] = (d.style.translate || "0px 0px").split(" ").map((v) => parseFloat(v) || 0);
  const startX = e.clientX;
  const startY = e.clientY;
  const move = (m: PointerEvent) => {
    // Kept where at least DIALOG_KEEP pixels of it, and its top edge, stay in the window.
    const dx = Math.min(Math.max(m.clientX - startX, DIALOG_KEEP - box.right), innerWidth - DIALOG_KEEP - box.left);
    const dy = Math.min(Math.max(m.clientY - startY, -box.top), innerHeight - DIALOG_KEEP - box.top);
    d.style.translate = `${x0 + dx}px ${y0 + dy}px`;
  };
  const stop = () => {
    removeEventListener("pointermove", move);
    removeEventListener("pointerup", stop);
    removeEventListener("pointercancel", stop);
  };
  addEventListener("pointermove", move);
  addEventListener("pointerup", stop);
  addEventListener("pointercancel", stop);
  d.addEventListener("close", () => (d.style.translate = ""), { once: true });
}
// Desktop queue widths below which it shows the grid, then one column, then hides (closing when let go).
const QUEUE_BREAKS = { grid: 380, oneCol: 260, hide: 160 };
// The sidebar holds its minimum width while dragged down to the hide width, and closes below it. The minimum fits
// the Pull requests heading (its words, "Group:" with its dropdown, its icon) on one line, which takes 312px.
const SIDEBAR_BREAKS = { min: 320, hide: 160 };

// Whether the app runs on the desktop, where focusing a text field is fine; a phone would open its keyboard.
const onDesktop = () => !isRemote && !phoneLayout.matches;

// Whether the window has the phone layout, following changes: the chat moves between the queue and a drawer.
const usePhone = () =>
  useSyncExternalStore(
    (changed) => (phoneLayout.addEventListener("change", changed), () => phoneLayout.removeEventListener("change", changed)),
    () => phoneLayout.matches,
  );

// On the desktop, type to the selected agent at once.
function focusMessageBox() {
  if (onDesktop())
    requestAnimationFrame(() => document.querySelector<HTMLTextAreaElement>(".log-send textarea")?.focus());
}

// Why an item that would start waits while macOS memory pressure is high (queue.rs `MEMORY_SHORT`).
const MEMORY_SHORT = "Memory is short";

// What an item waits for, from its `waiting` reason: memory, or else a working tree.
function waitingText(reason: string) {
  return reason === MEMORY_SHORT ? reason : `Waiting for a working tree: ${reason}`;
}

// What a sad panda stands for: a full limit (queue.rs `FullLimits`), that is every worker busy, this project's Work in
// Progress Limit reached, or every queue working tree in use; or macOS memory pressure holding back every start.
type PandaMark = "robot" | "wip" | "folder" | "memory";

// The badge in a sad panda's lower right corner that says what keeps items from starting.
const PANDA_MARKS: Record<PandaMark, ReactNode> = {
  robot: (
    <g className="panda-mark">
      <path d="M17 10.6v1.2" stroke="currentColor" strokeWidth="0.8" strokeLinecap="round" />
      <circle cx="17" cy="10.4" r="0.7" fill="currentColor" />
      <rect x="13.4" y="11.8" width="7.2" height="6" rx="1.4" fill="currentColor" />
      <circle cx="15.6" cy="14.6" r="0.9" fill="#fff" />
      <circle cx="18.4" cy="14.6" r="0.9" fill="#fff" />
    </g>
  ),
  wip: (
    <g className="panda-mark">
      <rect x="10.6" y="12" width="9.4" height="6" rx="1.4" fill="currentColor" />
      <text x="15.3" y="16.6" textAnchor="middle" fontSize="4.4" fontWeight="700" fill="#fff" fontFamily="system-ui, sans-serif">
        WIP
      </text>
    </g>
  ),
  folder: (
    <g className="panda-mark">
      <path d="M12.6 12.2h2.8l1 1.1h3.4v4.5h-7.2z" fill="currentColor" />
      <path d="M12.6 14.2h7.2" stroke="#fff" strokeWidth="0.6" />
    </g>
  ),
  memory: (
    <g className="panda-mark">
      <path d="M14.2 10.9v1M16 10.9v1M17.8 10.9v1M14.2 16.9v1M16 16.9v1M17.8 16.9v1" stroke="currentColor" strokeWidth="0.7" />
      <rect x="12.8" y="11.9" width="6.4" height="5" rx="0.8" fill="currentColor" />
      <rect x="14.6" y="13.4" width="2.8" height="2" rx="0.3" fill="#fff" />
    </g>
  ),
};

// A sad panda on a queue heading for what keeps its items from starting; `mark` says what, and `title` is the hover
// text that says it in words.
function SadPanda({ mark, title }: { mark: PandaMark; title: string }) {
  return (
    <svg className="sad-panda" data-mark={mark} viewBox="0 0 20 18" width="20" height="18" role="img" aria-label={title}>
      <title>{title}</title>
      <circle cx="3.5" cy="4" r="2.2" fill="#222" />
      <circle cx="12.5" cy="4" r="2.2" fill="#222" />
      <circle cx="8" cy="9" r="6" fill="#fff" stroke="#222" strokeWidth="0.8" />
      <ellipse cx="5.6" cy="8.4" rx="1.5" ry="1.9" fill="#222" transform="rotate(25 5.6 8.4)" />
      <ellipse cx="10.4" cy="8.4" rx="1.5" ry="1.9" fill="#222" transform="rotate(-25 10.4 8.4)" />
      <circle cx="5.8" cy="8.6" r="0.5" fill="#fff" />
      <circle cx="10.2" cy="8.6" r="0.5" fill="#fff" />
      <path d="M4.6 6.4l1.6-0.7M11.4 6.4l-1.6-0.7" stroke="#222" strokeWidth="0.6" strokeLinecap="round" />
      <ellipse cx="8" cy="10.6" rx="0.8" ry="0.5" fill="#222" />
      <path d="M6.6 13c0.8-0.8 2-0.8 2.8 0" fill="none" stroke="#222" strokeWidth="0.7" strokeLinecap="round" />
      <path d="M5.4 10.2v1.2" stroke="#4a90d9" strokeWidth="0.7" strokeLinecap="round" />
      {PANDA_MARKS[mark]}
    </svg>
  );
}

// The state of a dialog opened from `button`, which gets the focus back when the dialog closes.
function useDialogButton() {
  const [open, setOpen] = useState(false);
  const button = useRef<HTMLButtonElement>(null);
  const show = () => setOpen(true);
  const close = () => {
    setOpen(false);
    button.current?.focus();
  };
  return { open, button, show, close };
}

// Input types that hold no typed text, so the browser has nothing to complete in them.
const NON_TEXT_INPUTS = new Set(["checkbox", "radio", "range", "button", "submit"]);

function isTextField(el: Element): el is HTMLInputElement | HTMLTextAreaElement {
  return el instanceof HTMLTextAreaElement || (el instanceof HTMLInputElement && !NON_TEXT_INPUTS.has(el.type));
}

function switchOffSuggestions(el: Element) {
  if (!isTextField(el)) return;
  el.setAttribute("autocomplete", "off");
  el.setAttribute("autocorrect", "off");
}

// Turns off the browser's autofill and WebKit's suggestion bar on every text field in the page, those drawn later
// included: each field already there now, each one that gets focus (when WebKit decides whether to offer
// suggestions), and each one added to the page. Spell checking is left to the field.
function noAutocomplete(root: Document = document) {
  root.querySelectorAll("input, textarea").forEach(switchOffSuggestions);
  root.addEventListener("focusin", (e) => e.target instanceof Element && switchOffSuggestions(e.target), true);
  new MutationObserver((records) =>
    records.forEach((r) =>
      r.addedNodes.forEach((n) => {
        if (!(n instanceof Element)) return;
        switchOffSuggestions(n);
        n.querySelectorAll("input, textarea").forEach(switchOffSuggestions);
      }),
    ),
  ).observe(root.body, { childList: true, subtree: true });
}

export { baseName, showsDependabot, coldAsk, coldListeners, coldNote, collapsed, collapsedError, confirmCold, deklonkOn, dragDialog, focusMessageBox, hasWorker, itemTitle, MEMORY_SHORT, MODELS, noAutocomplete, noteCold, onDesktop, openLink, phoneLayout, plural, cachePrs, forgetMergedPr, PR_CACHE_KEY, PR_LINK, PR_LINK_EVENT, PR_MERGED_EVENT, prCache, prCacheAt, QUEUE_BREAKS, QUEUE_LINK, QUEUE_ERROR_EVENT, QUEUE_LINK_EVENT, queueConflicts, queueFix, reportQueueError, SadPanda, SIDEBAR_BREAKS, seedCollapsed, setWorktrees, subscribeCollapsed, toggleCollapsed, unreadKey, useDialogButton, useDraft, usePhone, usePoll, useRefocus, useSavedScroll, useVerdicts, waitingText, workOn, worktreesOf, workPersonas };
export type { Account, AccountKind, ArchivedItem, ArchiveTarget, Asked, Cold, Conflict, Folder, FullLimits, PandaMark, Persona, Project, PullRequest, QueueBusy, QueueCall, QueueItem, Repo, Row, Session, SetupCheck, Times, ToolCount, Usage, View, Worker };
