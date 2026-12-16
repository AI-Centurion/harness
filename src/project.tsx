import { useEffect, useLayoutEffect, useRef, useState, useSyncExternalStore, type CSSProperties, type KeyboardEvent, type ReactNode, type Ref, type RefObject } from "react";
import { invoke, isRemote, shown, UNREACHABLE } from "./transport";
import { copyText } from "./clipboard";
import { CopyIcon } from "./CopyIcon";
import { Fragment } from "react/jsx-runtime";
import { baseName, cachePrs, coldNote, collapsed, type Conflict, deklonkOn, focusMessageBox, openLink, phoneLayout, plural, prCache, type Project, type PullRequest, QUEUE_LINK, queueConflicts, queueFix, type QueueItem, type Repo, type Row, SadPanda, type Session, setWorktrees, showsDependabot, subscribeCollapsed, toggleCollapsed, unreadKey, usePoll, useRefocus, useVerdicts, type View, type Worker, workOn } from "./util";
import { AgentHeads, AgentIcon, ArtifactIcon, BranchIcon, CommentIcon, ContextIcon, ConversationIcon, ExternalIcon, FileIcon, Icon, MonitorIcon, PauseIcon, PullIcon, ReviewIcon, TrashIcon, TreeIcon } from "./icons";
import { ChecksMark, MergedMark } from "./diff";
import { AgentDot, Dot, RobotHead } from "./queue";
import { BranchFileTree, type ChangedFile, FileTree, toggled } from "./files";

const usagePercent = (u: number) => (u === 0 ? "none" : u < 1 ? "less than 1%" : `about ${Math.round(u)}%`);
const usageText = ([fiveHour, week]: [number, number]) =>
  `Estimated use by this project: ${usagePercent(fiveHour)} of the Claude account's 5-hour limit and ${usagePercent(week)} of its weekly limit`;

// Copies a repository's origin URL, or its folder path when it has no origin; the icon turns to a tick for a second.
function CopyAddressButton({ path }: { path: string }) {
  const [done, setDone] = useState(false);
  const label = done ? "Copied" : "Copy repo address";
  return (
    <button
      className="copy-address"
      aria-label={label}
      title={label}
      onClick={async (ev) => {
        const inside = ev.currentTarget.parentElement!;
        const url = await invoke<string | null>("origin_url", { cwd: path }).catch(() => null);
        if (!(await copyText(url || path, inside))) return;
        setDone(true);
        setTimeout(() => setDone(false), 1000);
      }}
    >
      <CopyIcon done={done} />
    </button>
  );
}

// A session or agent line in the sidebar; the name truncates, the marks do not. An agent's persona, model
// and tokens sit after its name on the top row.
function AgentLine({
  name,
  working,
  fable,
  intent,
  waiting,
  waitingLabel = "Waiting for an agent",
  selected,
  expanded,
  onSelect,
  icon,
  kind,
  mark,
  dot,
  onDoubleClick,
  lineRef,
}: {
  name: string;
  working: boolean;
  // What it is doing, in a few words; shown only while it works.
  intent?: string;
  fable?: boolean;
  waiting?: boolean;
  // What the hourglass says it waits for.
  waitingLabel?: string;
  selected: boolean;
  // Whether the panel under a session line is open; left out for agent lines.
  expanded?: boolean;
  onSelect: () => void;
  icon?: ReactNode;
  // Before the state mark: what kind of agent the row is.
  kind?: ReactNode;
  // Replaces the state mark, for a folder with no Claude session.
  mark?: ReactNode;
  dot?: ReactNode;
  onDoubleClick?: () => void;
  // The row's button, for putting focus back on it.
  lineRef?: Ref<HTMLButtonElement>;
}) {
  return (
    <button
      ref={lineRef}
      className="line"
      aria-current={selected ? "true" : undefined}
      aria-expanded={expanded}
      onClick={onSelect}
      onDoubleClick={onDoubleClick}
    >
      {dot && <span className="gutter">{dot}</span>}
      {kind}
      {mark ?? (working ? (
        <span className="spinner" role="img" aria-label="Working" />
      ) : waiting ? (
        <span className="hourglass" role="img" aria-label={waitingLabel}>
          ⏳
        </span>
      ) : (
        <span className="orb" role="img" aria-label="Ready" />
      ))}
      <span className="label">
        <span className="top">
          <span className="who">{name}</span>
        </span>
        {/* An idle agent's intent is stale, so the grey line shows only while it works. */}
        {intent && working && (
          <span className="intent" title={intent}>
            {intent}
          </span>
        )}
      </span>
      {fable && (
        <span className="fable" role="img" aria-label="Fable">
          🧠
        </span>
      )}
      {icon}
    </button>
  );
}

// A button for each address an agent left running in the background for you to look at (sessions.rs
// `BackgroundTasks`), after its row's name; each opens its address in the browser. Beside the row's button, not in it,
// so a click opens the address without selecting the row.
function PreviewButtons({ urls = [] }: { urls?: string[] }) {
  return urls.map((url) => (
    <button key={url} className="preview" aria-label={`Open ${url}`} title={`Left running for you to look at: ${url}`} onClick={() => openLink(url, true)}>
      <MonitorIcon />
    </button>
  ));
}

// A working tree row's view-transition-name, the same in its group and under its agent.
const moveName = (path: string) => `tree-${path.replace(/[^\w-]/g, "_")}`;
// Whether a working tree is a slot of a pool: `wt-<n>` or `wtc-<n>`, either followed by `-<agent name>`, or
// `agent-<n>` as in the old pools (git.rs `is_slot`).
const isSlot = (path: string) => /^(wtc?-\d+(-.+)?|agent-\d+(-.+)?)$/.test(baseName(path));
// Whether a working tree is the copy of `main` triagers read (git.rs `triage_copy`), which Harness keeps for itself.
const isTriageCopy = (path: string) => path.includes("/harness-harness/triage/");

// A slot of the pool as its folder's name and the branch of `holder`, the queue item that holds it (its recorded
// branch, also while the slot is detached), or for a conversation the branch checked out there; any other working
// tree by its folder's name.
const treeLabel = (w: Repo["worktrees"][number], holder?: QueueItem) =>
  isSlot(w.path) ? `${baseName(w.path)} ${(holder?.state !== "talking" && holder?.branch) || w.branch || "detached"}` : baseName(w.path);

// The state of a pull request's CI checks, in the agent marks' column; a blank of the same width
// when it has none but another pull request in the list has a mark, so the titles line up.
// The wave's timing: each letter's lightening lasts WAVE_MS (as .wave span in styles.css) and
// starts WAVE_STEP after the one before.
const WAVE_MS = 300;
const WAVE_STEP = 25;

// A panel group: a heading that collapses its contents when clicked. Each fetch start bumps `fetches`,
// which remounts the letters so they play one whole wave, lightening in turn; if the fetch is still
// `busy` 2 s after the wave ends, a spinner shows until it finishes. Collapsed, neither plays, and
// expanding plays one pass. Screen readers get the words from the label. Collapsed, the group is only a
// small button with its icon and `count`, the rows it hides (undefined while the list is not loaded yet),
// which the panel's styles move to a row at its foot; a red or blue `dot` sits inside the parentheses.
function Group({
  project,
  text,
  icon,
  fetches,
  busy,
  count,
  dot,
  action,
  children,
}: {
  project: string;
  text: string;
  icon: ReactNode;
  fetches: number;
  busy: boolean;
  count: number | undefined;
  dot?: "asking" | "blocked" | "ready" | "unread";
  // A button right after the heading's words, such as Important files' +.
  action?: ReactNode;
  children: ReactNode;
}) {
  const key = `${project}/${text}`;
  const shut = useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(key));
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    if (shut || !busy) return;
    const timer = setTimeout(() => setSlow(true), WAVE_MS + WAVE_STEP * (text.length - 1) + 2000);
    return () => clearTimeout(timer);
  }, [fetches, busy, shut, text]);
  if (shut) {
    const label = [text, count !== undefined && `${count} hidden`, dot && (dot === "unread" ? "something here changed" : "something here is waiting for you")].filter(Boolean).join(", ");
    return (
      <button className="shut" aria-label={label} title={label} aria-expanded={false} onClick={() => toggleCollapsed(key)}>
        {icon}
        {(count !== undefined || dot) && (
          <span aria-hidden="true">
            ({count}
            {dot && <Dot kind={dot} />})
          </span>
        )}
      </button>
    );
  }
  return (
    <>
      <h3>
        <button aria-label={text} aria-expanded onClick={() => toggleCollapsed(key)}>
          <span key={fetches} className="wave" aria-hidden="true">
            {[...text].map((c, i) => (
              <span key={i} style={{ animationDelay: `${i * WAVE_STEP}ms` }}>
                {c}
              </span>
            ))}
          </span>
        </button>
        {action}
        {slow && <span className="spinner" role="status" aria-label={`Loading ${text.toLowerCase()}`} />}
        {icon}
      </h3>
      {children}
    </>
  );
}

// Folder and pull request number -> the head commit whose failed checks (conflicts) were last queued for fixing, so
// the 5 s poll adds one item per push. Entries go once their pull request leaves the list.
const CHECKS_TOLD_KEY = "checksTold";
const CONFLICTS_TOLD_KEY = "conflictsTold";
const loadTold = (k: string): Record<string, string> => {
  try {
    const v = JSON.parse(localStorage.getItem(k) ?? "{}");
    return v && typeof v === "object" && !Array.isArray(v) ? v : {};
  } catch {
    return {};
  }
};
const checksTold = loadTold(CHECKS_TOLD_KEY);
const conflictsTold = loadTold(CONFLICTS_TOLD_KEY);

// A pull request with the folder of the repository it belongs to; numbers repeat across repositories.
type FolderPr = PullRequest & { cwd: string };
const prKey = (p: FolderPr) => `${p.cwd}#${p.number}`;

type Nestable = { cwd: string; headRefName: string; baseRefName?: string; state?: string; files?: string[] };
type Nested<T> = { pr: T; depth: number };

// A branch in its own repository, as working trees and pull requests are matched by both.
const formatBranchKey = (cwd: string, branch: string | null | undefined) => `${cwd}\n${branch}`;

// The pull requests on each branch, under the branch's key.
function indexByHead<T extends Nestable>(prs: T[]) {
  const byHead = new Map<string, T[]>();
  for (const p of prs) {
    const k = formatBranchKey(p.cwd, p.headRefName);
    byHead.set(k, [...(byHead.get(k) ?? []), p]);
  }
  return byHead;
}

// Each pull request's parent: the first other one in `prs` whose branch it goes into.
function findParents<T extends Nestable>(prs: T[]) {
  const byHead = indexByHead(prs);
  const parent = new Map<T, T>();
  for (const p of prs) {
    const q = byHead.get(formatBranchKey(p.cwd, p.baseRefName))?.find((q) => q !== p);
    if (q) parent.set(p, q);
  }
  return parent;
}

// Each parent's children, in `prs` order.
function listChildren<T>(prs: T[], parent: Map<T, T>) {
  const children = new Map<T, T[]>();
  for (const p of prs) {
    const q = parent.get(p);
    if (q) children.set(q, [...(children.get(q) ?? []), p]);
  }
  return children;
}

// `prs` in the same order, except that a pull request into another listed one's branch in the same folder comes right
// after it (after its earlier children), one level deeper, to any depth. Only those `nests` allows are moved or nested.
// A merged one is listed only under its parent.
export function nestPrs<T extends Nestable>(prs: T[], nests: (p: T) => boolean): Nested<T>[] {
  // Each pull request's parent and children worked out once: the panel nests on every render, and `nests` scans the list.
  const parent = findParents(prs.filter(nests));
  const children = listChildren(prs, parent);
  const out: Nested<T>[] = [];
  const seen = new Set<T>();
  const add = (p: T, depth: number) => {
    if (seen.has(p)) return;
    seen.add(p);
    out.push({ pr: p, depth });
    children.get(p)?.forEach((c) => add(c, depth + 1));
  };
  const roots = prs.filter((p) => p.state !== "MERGED");
  roots.filter((p) => !parent.has(p)).forEach((p) => add(p, 0));
  // Two pull requests into each other's branches have no root; they stay, unnested.
  roots.forEach((p) => add(p, 0));
  return out;
}

export type PrGrouping = "files" | "repo" | "branch";
export const PR_GROUPINGS: [PrGrouping, string][] = [["files", "Conflicts"], ["repo", "Repo"], ["branch", "Branch name"]];

// One folder's pull requests nested, then split into chains: a top pull request and those nested under it.
function splitChains<T extends Nestable>(prs: T[]) {
  const chains: Nested<T>[][] = [];
  for (const r of nestPrs(prs, () => true)) {
    if (r.depth === 0) chains.push([r]);
    else chains[chains.length - 1].push(r);
  }
  return chains;
}

// For each chain, whether it changes a file another chain changes.
function findFileSharing<T extends Nestable>(chains: Nested<T>[][]) {
  const paths = chains.map((c) => new Set(c.flatMap((r) => r.pr.files ?? [])));
  const count = new Map<string, number>();
  for (const set of paths) for (const f of set) count.set(f, (count.get(f) ?? 0) + 1);
  return paths.map((set) => [...set].some((f) => count.get(f)! > 1));
}

// One folder's rows for the "files" grouping: the chains that share no file, then those that do.
function groupRepoByFiles<T extends Nestable>(prs: T[], cwd: string, multi: boolean) {
  const chains = splitChains(prs.filter((p) => p.cwd === cwd));
  const sharesFiles = findFileSharing(chains);
  const repo = multi ? baseName(cwd) : undefined;
  const group = (sharing: boolean, heading: string) => chains.filter((_, i) => sharesFiles[i] === sharing).flatMap((c) => c.map((r) => ({ ...r, heading, repo })));
  return [...group(false, "No shared files"), ...group(true, "Shared files")];
}

type Ordering<T> = { ordered: T[]; headingOf: (p: T) => string | undefined };

// The "repo" grouping: by repo in `cwds` order, under the repo's name when there are several.
function orderByRepo<T extends Nestable>(prs: T[], cwds: string[], multi: boolean): Ordering<T> {
  return {
    ordered: [...prs].sort((a, b) => cwds.indexOf(a.cwd) - cwds.indexOf(b.cwd)),
    headingOf: (p) => (multi ? baseName(p.cwd) : undefined),
  };
}

// The "branch" grouping: each shared branch's pull requests together under its name, then the rest.
function orderByBranch<T extends Nestable>(prs: T[], sharesBranch: (p: T) => boolean): Ordering<T> {
  const anyShared = prs.some(sharesBranch);
  return {
    ordered: [
      ...prs.flatMap((p, _, all) => {
        if (!sharesBranch(p)) return [];
        const onBranch = all.filter((q) => q.headRefName === p.headRefName);
        return onBranch[0] === p ? onBranch : [];
      }),
      ...prs.filter((p) => !sharesBranch(p)),
    ],
    headingOf: (p) => (sharesBranch(p) ? p.headRefName : anyShared ? "Not grouped" : undefined),
  };
}

// `prs` ordered and nested (`nestPrs`) for the Pull requests list, each row with the heading it sits under and, in
// "files", the repo heading above that; a nested row has its top row's headings. Headings are left out where they
// would tell nothing (one repo, an empty group, no shared branch). "files": by repo in `cwds` order, then the chains
// (a top pull request and those nested under it) that change no file another chain in the repo changes, then the
// rest. "repo": by repo in `cwds` order. "branch": pull requests of different repos on the same branch together under
// its name, the rest after them under "Not grouped".
export function groupPrs<T extends Nestable>(prs: T[], mode: PrGrouping, cwds: string[]): { pr: T; depth: number; heading?: string; repo?: string }[] {
  const multi = cwds.length > 1;
  if (mode === "files") return cwds.flatMap((cwd) => groupRepoByFiles(prs, cwd, multi));
  const sharesBranch = (p: T) => mode === "branch" && multi && prs.some((q) => q.cwd !== p.cwd && q.headRefName === p.headRefName);
  const { ordered, headingOf } = mode === "repo" ? orderByRepo(prs, cwds, multi) : orderByBranch(prs, sharesBranch);
  // Shared-branch groups keep their place under the branch's name; the others nest under the pull request they go into.
  let top: string | undefined;
  return nestPrs(ordered, (p) => !sharesBranch(p)).map((n) => {
    if (n.depth === 0) top = headingOf(n.pr);
    return { ...n, heading: top };
  });
}

// usePoll for several folders at once: each folder's last answer under its path, fetch starts summed,
// busy while any call is in flight.
function usePolls<T>(cmd: string, cwds: string[], open: boolean, ms: number) {
  const [results, setResults] = useState<Record<string, T | string>>({});
  const [fetches, setFetches] = useState(0);
  const [inFlight, setInFlight] = useState(0);
  const key = cwds.join("\n");
  useEffect(() => {
    if (!open) return;
    let stopped = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    for (const cwd of key ? key.split("\n") : []) {
      const load = () => {
        setFetches((n) => n + 1);
        setInFlight((n) => n + 1);
        shown()
          .then(() => invoke<T>(cmd, { cwd }))
          .then(
            (r) => !stopped && setResults((m) => ({ ...m, [cwd]: r })),
            // The phone lost the Mac: keep the last answer, as the bar at the top says so.
            (e) => !stopped && e !== UNREACHABLE && setResults((m) => ({ ...m, [cwd]: String(e) })),
          )
          .then(() => {
            if (stopped) return;
            setInFlight((n) => n - 1);
            timers.push(setTimeout(load, ms));
          });
      };
      load();
    }
    return () => {
      stopped = true;
      timers.forEach(clearTimeout);
      setInFlight(0);
    };
  }, [cmd, key, open, ms]);
  return [results, fetches, inFlight > 0] as const;
}

// Slides open under the selected row: the project's queue workers, the project's folders (for the project row),
// then, merged across `cwds`, the pull requests of their repositories, their Markdown and CLAUDE.md
// files, the repositories' branches (less those with an open pull request) and linked working trees.
// With more than one folder each row starts with its repository's folder name.
type FolderRepo = Repo & { cwd: string };
type ImportantFile = { label: string; path: string; cwd: string };
type AddedFile = { label: string; path: string; cwd: string | undefined };
type FileBlock = { heading: string; found: ImportantFile[]; added: AddedFile[] };
type Verdicts = ReturnType<typeof useVerdicts>;
type AgentWork = ReturnType<typeof workOn>[number];
// A working tree row with the files under it, which its button shows and hides.
type FileTrees = { expandLabel: (path: string, name: ReactNode) => ReactNode; fileTree: (path: string) => ReactNode };

// The folders' git answers split into the repositories that loaded and the errors of those that did not.
function splitRepos(repos: Record<string, Repo | string>, cwds: string[], pre: (cwd: string) => string) {
  const repoList: FolderRepo[] = cwds.flatMap((cwd) => {
    const answer = repos[cwd];
    return answer && typeof answer === "object" ? [{ cwd, ...answer }] : [];
  });
  const repoErrors = cwds.flatMap((cwd) => {
    const answer = repos[cwd];
    return typeof answer === "string" ? [`${pre(cwd)}${answer}`] : [];
  });
  return { repoList, repoErrors };
}

// owner/name of each context folder's origin remote, for its row in Project context.
function useFolderRepos(projectContexts?: string[]) {
  const [folderRepos, setFolderRepos] = useState<Record<string, string>>({});
  const foldersKey = projectContexts?.join("\n") ?? "";
  useEffect(() => {
    const list = foldersKey ? foldersKey.split("\n") : [];
    if (!list.length) return;
    let stopped = false;
    invoke<(string | null)[]>("folder_repos", { paths: list })
      .then((r) => !stopped && setFolderRepos(Object.fromEntries(list.flatMap((f, i) => (r[i] ? [[f, r[i]]] : [])))))
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [foldersKey]);
  return folderRepos;
}

// The folders' cached pull request lists, one folder's after another's in folder order; undefined until one is cached.
function readCachedPrs(cwds: string[]): FolderPr[] | undefined {
  const loaded = cwds.filter((cwd) => prCache.has(cwd));
  // shortcut: one folder's pull requests after another's, in folder order; sort by date if the first five should mix them.
  return loaded.length ? loaded.flatMap((cwd) => prCache.get(cwd)!.map((p) => ({ ...p, cwd }))) : undefined;
}

// `errors` with `cwd`'s error set, or removed when `error` is null.
function replaceFolderError(errors: Record<string, string>, cwd: string, error: string | null) {
  const next = { ...errors };
  if (error === null) delete next[cwd];
  else next[cwd] = error;
  return next;
}

// A pull request gone from the list may have been merged elsewhere: tidy up after it as the
// Merge button does. The cached list survives a restart, so a merge while the app was closed
// is cleaned up on the folder's first fetch. shortcut: only for pull requests in the last list
// stored for the folder, and only once a panel for it is fetching; a merge from the app's own
// button also comes through here once and finds nothing left. Only pull requests I am involved in, as the
// list's filter decides: a colleague's merge is no news to the queue and its branches are not mine to delete.
// One merged into its parent's branch stays in the list as merged: it is cleaned up when it turns merged, not again.
function cleanUpMergedPrs(
  cwd: string,
  fresh: PullRequest[],
  relevant: (p: PullRequest) => boolean,
  onNote: (note: string) => void,
  onError: (e: string) => void,
) {
  for (const old of prCache.get(cwd) ?? []) {
    if (old.state === "MERGED" || fresh.some((p) => p.number === old.number && p.state !== "MERGED") || !relevant(old)) continue;
    // null: not merged (closed), so no notice.
    invoke<{ note: string; conflicts: Conflict[] } | null>("clean_up_merged", { cwd, number: old.number }).then(
      (left) => {
        if (left === null) return;
        // No panel is open for a merge made elsewhere, so what the clean-up left undone shows in this list.
        if (left.note) onNote(`#${old.number}: ${left.note}`);
        queueConflicts(cwd, left.conflicts);
      },
      (e) => onError(String(e)),
    );
  }
}

const formatToldKey = (cwd: string, n: number) => `${cwd}\n${n}`;

// Drops the told entries of `cwd`'s pull requests that left its list.
function forgetToldPrs(cwd: string, fresh: PullRequest[]) {
  for (const told of [checksTold, conflictsTold])
    for (const key of Object.keys(told)) if (key.startsWith(`${cwd}\n`) && !fresh.some((p) => formatToldKey(cwd, p.number) === key)) delete told[key];
}

// Failed checks or a conflict on a pull request I opened: an item at the front of the queue fixes them, unless
// a queue worker already has the pull request (queue.rs `add_finishing`). One item per head commit.
function queueFixesForPr(cwd: string, p: PullRequest) {
  if (!p.mine || !p.headRefOid || p.state === "MERGED") return;
  const told = formatToldKey(cwd, p.number);
  // A conflict with the base branch, however it came (a push to it outside the app, a merge on GitHub), gets
  // the same item a merge's clean-up adds.
  if (p.mergeable === "CONFLICTING" && conflictsTold[told] !== p.headRefOid) {
    conflictsTold[told] = p.headRefOid;
    queueFix("conflict", { cwd, number: p.number, title: p.title, branch: p.headRefName, note: "" });
  }
  if (p.checks.state !== "failed" || checksTold[told] === p.headRefOid) return;
  checksTold[told] = p.headRefOid;
  queueFix("checks", { cwd, number: p.number, title: p.title, branch: p.headRefName, note: p.checks.failing.join(", ") });
}

// shortcut: only while a panel for the folder is fetching, like the merge clean-up.
function queueFixesForFolder(cwd: string, fresh: PullRequest[]) {
  forgetToldPrs(cwd, fresh);
  fresh.forEach((p) => queueFixesForPr(cwd, p));
  try {
    localStorage.setItem(CHECKS_TOLD_KEY, JSON.stringify(checksTold));
    localStorage.setItem(CONFLICTS_TOLD_KEY, JSON.stringify(conflictsTold));
  } catch {}
}

// How long a folder's polls must fail in a row before the error shows. It counts time, not failures: the back end
// caches each GitHub answer, errors included, for 30 s, so one GitHub failure reaches the sidebar several times.
const PR_ERROR_DELAY_MS = 90_000;

// Asked of the Mac every 5 s per folder; the Mac calls GitHub at most every 30 s per repository and
// shares that answer with the phone, so the list can be up to 30 s old. The cached lists show at
// once; fetches start on every opening and then every 5 s. Each answer cleans up after merges, queues
// fixes and updates the cache.
export function usePullRequestPolls(
  cwds: string[],
  open: boolean,
  onPrs: (cwd: string, prs: PullRequest[]) => void,
  relevantRef: { current: (p: FolderPr) => boolean },
  pre: (cwd: string) => string,
) {
  const [prsErrors, setPrsErrors] = useState<Record<string, string>>({});
  // What Harness's clean-up after a merge seen in the list left undone, until dismissed.
  const [mergeNotes, setMergeNotes] = useState<string[]>([]);
  const [prsFetch, setPrsFetch] = useState(0);
  const [prsInFlight, setPrsInFlight] = useState(0);
  const cwdsKey = cwds.join("\n");
  useEffect(() => {
    if (!open) return;
    const list = cwdsKey ? cwdsKey.split("\n") : [];
    let stopped = false;
    const timers: ReturnType<typeof setTimeout>[] = [];
    // A late answer still updates its own folder's entry; `stopped` keeps it off the new folder's screen.
    const setError = (cwd: string, e: string | null) => !stopped && setPrsErrors((m) => replaceFolderError(m, cwd, e));
    const receive = (cwd: string, r: PullRequest[]) => {
      cleanUpMergedPrs(
        cwd,
        r,
        (old) => relevantRef.current({ ...old, cwd }),
        (note) => !stopped && setMergeNotes((m) => [...m, `${pre(cwd)}${note}`]),
        (e) => setError(cwd, e),
      );
      queueFixesForFolder(cwd, r);
      cachePrs(cwd, r);
      onPrs(cwd, r);
      delete failingSince[cwd];
      setError(cwd, null);
    };
    // When each folder's current run of failed polls began; a success ends the run.
    const failingSince: Record<string, number> = {};
    const fail = (cwd: string, e: unknown) => {
      failingSince[cwd] ??= Date.now();
      // With no earlier list to keep showing, the loading note would hide the failure, so it shows at once.
      if (!prCache.has(cwd) || Date.now() - failingSince[cwd] >= PR_ERROR_DELAY_MS) setError(cwd, String(e));
    };
    setPrsErrors({});
    for (const cwd of list) {
      const load = () => {
        setPrsFetch((n) => n + 1);
        setPrsInFlight((n) => n + 1);
        shown()
          .then(() => invoke<PullRequest[]>("pull_requests", { cwd }))
          .then(
            (r) => receive(cwd, r),
            (e) => fail(cwd, e),
          )
          .then(() => {
            if (stopped) return;
            setPrsInFlight((n) => n - 1);
            timers.push(setTimeout(load, 5000));
          });
      };
      load();
    }
    return () => {
      stopped = true;
      timers.forEach(clearTimeout);
      setPrsInFlight(0);
    };
  }, [cwdsKey, open]);
  const dismissNote = (i: number) => setMergeNotes((m) => m.filter((_, j) => j !== i));
  return { prsErrors, mergeNotes, dismissNote, prsFetch, prsBusy: prsInFlight > 0 };
}
type PullRequestPolls = ReturnType<typeof usePullRequestPolls>;

// The global CLAUDE.md is in every folder's list: it is listed once, with no folder name.
function collectFoundFiles(filesBy: Record<string, { label: string; path: string }[] | string>, cwds: string[]): ImportantFile[] {
  return cwds
    .flatMap((cwd) => {
      const f = filesBy[cwd];
      return Array.isArray(f) ? f.map((e) => ({ ...e, cwd })) : [];
    })
    .filter((f, i, all) => all.findIndex((g) => g.path === f.path) === i);
}

// A file the folders already list (the global CLAUDE.md, a top-level .md) shows once, as theirs.
function listAddedFiles(addedFiles: string[] | undefined, files: ImportantFile[], cwds: string[]): AddedFile[] {
  return (addedFiles ?? [])
    .filter((path) => !files.some((f) => f.path === path))
    .map((path) => ({ path, label: baseName(path), cwd: cwds.find((c) => path.startsWith(c + "/")) }));
}

// With several contexts the files sit under a heading per context; the rest (the global CLAUDE.md) go last, unheaded.
function groupFilesByFolder(multi: boolean, cwds: string[], files: ImportantFile[], addedRows: AddedFile[]): FileBlock[] {
  if (!multi) return [{ heading: "", found: files, added: addedRows }];
  return [
    ...cwds.map((c) => ({ heading: baseName(c), found: files.filter((f) => f.cwd === c && f.path.startsWith(c + "/")), added: addedRows.filter((f) => f.cwd === c) })),
    { heading: "", found: files.filter((f) => !f.path.startsWith(f.cwd + "/")), added: addedRows.filter((f) => !f.cwd) },
  ].filter((b) => b.found.length + b.added.length > 0);
}

const isCommentedOn = (commented: Record<string, number[] | string>, p: FolderPr) => {
  const c = commented[p.cwd];
  return Array.isArray(c) && c.includes(p.number);
};

// Whether I am involved in a pull request: author, reviewer, commenter, branch checked out in a linked working tree,
// or Dependabot's when the project's setting is on.
function makeRelevanceTest(repoList: FolderRepo[], commented: Record<string, number[] | string>, dependabotPrs: (cwd: string) => boolean) {
  const trees = repoList.flatMap((r) => r.worktrees.map((w) => formatBranchKey(r.cwd, w.branch)));
  return (p: FolderPr) =>
    p.involved !== false || (dependabotPrs(p.cwd) && !!p.dependabot) || isCommentedOn(commented, p) || trees.includes(formatBranchKey(p.cwd, p.headRefName));
}

// With the option on, only pull requests I am involved in, plus the open one, until "Show all" appends the others;
// unfiltered until a repository loads. The Branches group still uses the full list.
function filterPrs(prs: FolderPr[] | undefined, filtered: boolean, keep: (p: FolderPr) => boolean, all: boolean) {
  const involvedPrs = prs && filtered ? prs.filter(keep) : prs;
  const otherPrs = prs && involvedPrs ? prs.filter((p) => !involvedPrs.includes(p)) : [];
  return all && involvedPrs ? [...involvedPrs, ...otherPrs] : involvedPrs;
}

// How the list is grouped, chosen on its heading and kept per project across restarts.
function usePrGrouping(project: string) {
  const groupingKey = `${project}/prGrouping`;
  const [grouping, setGrouping] = useState<PrGrouping>(() => {
    const g = localStorage.getItem(groupingKey);
    // "mergeable" was the Ready mode, which Files replaced.
    return PR_GROUPINGS.some(([m]) => m === g) ? (g as PrGrouping) : "files";
  });
  useEffect(() => localStorage.setItem(groupingKey, grouping), [groupingKey, grouping]);
  return [grouping, setGrouping] as const;
}

function GroupingSelect({ grouping, onChoose }: { grouping: PrGrouping; onChoose: (m: PrGrouping) => void }) {
  // The heading folds on a click; the label and the dropdown must not reach it.
  return (
    <label className="pr-grouping" onClick={(e) => e.stopPropagation()} onMouseDown={(e) => e.stopPropagation()}>
      Group:
      <select aria-label="Group pull requests by" value={grouping} onChange={(e) => onChoose(e.target.value as PrGrouping)}>
        {PR_GROUPINGS.map(([m, label]) => (
          <option key={m} value={m}>
            {label}
          </option>
        ))}
      </select>
    </label>
  );
}

// A message every folder gives (GitHub's hourly limit) shows once, without a folder name.
function PrErrors({ errors, pre }: { errors: Record<string, string>; pre: (cwd: string) => string }) {
  const entries = Object.entries(errors);
  return entries
    .filter(([cwd, error]) => entries.find(([, other]) => other === error)![0] === cwd)
    .map(([cwd, error]) => (
      <p key={cwd} className="muted">{`${entries.filter(([, other]) => other === error).length > 1 ? "" : pre(cwd)}${error}`}</p>
    ));
}

function MergeNotes({ notes, onDismiss }: { notes: string[]; onDismiss: (i: number) => void }) {
  return notes.map((n, i) => (
    <p key={i} className="muted">
      {n}{" "}
      <button className="close" onClick={() => onDismiss(i)}>
        Dismiss
      </button>
    </p>
  ));
}

// What the status line says of the agents working on a pull request: one agent's newest step, never its item's title,
// which reads as the agent's prompt.
const describeWorkingAgents = (on: AgentWork[]) => (on.length === 1 ? on[0].text || "Working…" : "Agents are working on this");

type PrStatus = { text: string; agent?: AgentWork };

// What is spinning on a pull request, for the line under its row: the agents' step (with the first agent working, whose
// pane the line opens), else running checks.
function prStatus(p: FolderPr, agents: AgentWork[]): PrStatus | null {
  if (p.state === "MERGED") return null;
  const working = agents.filter((w) => w.working);
  if (working.length) return { text: describeWorkingAgents(working), agent: working[0] };
  return p.checks.state === "pending" ? { text: "Running checks" } : null;
}

// The mark before a pull request: merged, an agent waiting on it, or its checks.
function PrMark({ p, agents, gap }: { p: FolderPr; agents: AgentWork[]; gap: boolean }) {
  if (p.state === "MERGED") return <MergedMark />;
  if (agents.length === 0 || p.checks.state === "pending" || agents.some((w) => w.working))
    return <ChecksMark checks={p.checks} conflict={p.mergeable === "CONFLICTING"} gap={gap} locked={p.mergeStateStatus === "BLOCKED"} />;
  return <span className="hourglass" role="img" aria-label="Waiting" title="Waiting">⏳</span>;
}

const findYesVerdict = (verdicts: Verdicts, p: FolderPr) => verdicts.find((v) => v.yes && v.folder === p.cwd && v.number === p.number && v.head === p.headRefOid);
// Its item's wait: a checks item brought back while every working tree was held.
const findItemWait = (workers: Worker[], p: FolderPr) => workers.find((w) => w.branch === p.headRefName && w.waiting)?.waiting;

// The marks after a pull request's title.
function PrBadges({ p, workers, verdicts, commented }: { p: FolderPr; workers: Worker[]; verdicts: Verdicts; commented: boolean }) {
  const verdict = findYesVerdict(verdicts, p);
  const deklonk = deklonkOn(workers, p.headRefName);
  const waiting = findItemWait(workers, p);
  return (
    <>
      {verdict && <RobotHead title={`Would merge by itself: ${verdict.reason}`} />}
      {deklonk && <DeklonkMark item={deklonk} />}
      {waiting && <SadPanda reason={waiting} />}
      {p.reviewer && <ReviewIcon />}
      {commented && <CommentIcon />}
    </>
  );
}

// A repo heading before a row whose repo differs from the row above it, and a grouping heading before a row whose repo
// or heading differs.
type Headed = { heading?: string; repo?: string };
const startsRepo = (rows: Headed[], i: number) => rows[i].repo !== undefined && (i === 0 || rows[i - 1].repo !== rows[i].repo);
const startsGroup = (rows: Headed[], i: number) =>
  rows[i].heading !== undefined && (i === 0 || rows[i - 1].heading !== rows[i].heading || rows[i - 1].repo !== rows[i].repo);

// "Show all" adds the pull requests I am not involved in; once they are listed it reads "Show fewer" and takes them out again.
function ShowAllButton({ all, gap, onClick }: { all: boolean; gap: boolean; onClick: () => void }) {
  return (
    <li>
      <button className="item muted" aria-expanded={all} onClick={onClick}>
        {gap && <span className="mark" />}
        <span className="label">{all ? "Show fewer" : "Show all"}</span>
      </button>
    </li>
  );
}

// Whether a pull request is the one open in the view, when the view is this row's.
function makeOpenPrTest(view: View | null, rowKey: string) {
  const openPr = view?.session === rowKey ? view : undefined;
  return (p: FolderPr) => openPr?.pr === p.number && openPr.cwd === p.cwd;
}

// All listed pull requests, not only the first few, so titles do not shift when the list expands.
const needsMarkGap = (shownPrs: FolderPr[] | undefined, workers: Worker[]) =>
  !!shownPrs && shownPrs.some((p) => p.checks.state !== "none" || p.mergeable === "CONFLICTING" || workOn(workers, p.headRefName).length > 0);

type PrArrangement = {
  prs: FolderPr[] | undefined;
  filtered: boolean;
  relevant: (p: FolderPr) => boolean;
  isOpen: (p: FolderPr) => boolean;
  all: boolean;
  grouping: PrGrouping;
  cwds: string[];
  workers: Worker[];
};

// The pull requests the list shows, grouped and nested, with the group's count and dot.
function arrangePrs({ prs, filtered, relevant, isOpen, all, grouping, cwds, workers }: PrArrangement) {
  const shownPrs = filterPrs(prs, filtered, (p) => relevant(p) || isOpen(p), all);
  // The open pull request stays listed, but does not take the button away when it is one Show fewer would hide.
  const hasOthers = !!prs && filtered && prs.some((p) => !relevant(p));
  const ready = (p: FolderPr) => relevant(p) && !!p.readyToMerge;
  const nested = shownPrs && groupPrs(shownPrs, grouping, cwds);
  return {
    visible: nested,
    hasOthers,
    ready,
    count: nested?.length,
    dot: shownPrs?.some(ready) ? ("ready" as const) : undefined,
    markGap: needsMarkGap(shownPrs, workers),
  };
}
type ArrangedPrs = ReturnType<typeof arrangePrs>;

// The notes above the list: loading, the folders' errors, and what clean-ups after merges left undone.
function PrNotes({ loaded, repoErrors, polls, pre }: { loaded: boolean; repoErrors: string[]; polls: PullRequestPolls; pre: (cwd: string) => string }) {
  return (
    <>
      {!loaded && !repoErrors.length && <p className="muted">Loading…</p>}
      {repoErrors.map((e) => (
        <p key={e} className="muted">{e}</p>
      ))}
      {loaded && <PrErrors errors={polls.prsErrors} pre={pre} />}
      <MergeNotes notes={polls.mergeNotes} onDismiss={polls.dismissNote} />
    </>
  );
}

type PrRowProps = {
  p: FolderPr;
  depth: number;
  stripe: boolean;
  relevant: boolean;
  current: boolean;
  status: PrStatus | null;
  ready: boolean;
  onOpen: () => void;
  onOpenAgent: (item: number) => void;
  children: ReactNode;
};

// The line under a pull request's row: its spinner under the row's title, and what is running after it. With an agent
// working, it shows the agent's number and opens the agent's pane; running checks alone is not a button.
function PrStatusLine({ status, depth, onOpenAgent }: { status: PrStatus; depth: number; onOpenAgent: (item: number) => void }) {
  const style = { "--depth": depth } as CSSProperties;
  const { text, agent } = status;
  const body = (
    <>
      <span className="spinner" aria-hidden="true" />
      {agent && <AgentIcon label="Worker" number={agent.number} name={agent.agentName} />}
      <span className="pr-status-text" title={text}>{text}</span>
    </>
  );
  if (!agent) return <div className="pr-status" style={style}>{body}</div>;
  return <button className="pr-status" style={style} onClick={() => onOpenAgent(agent.item)}>{body}</button>;
}

function PrRow({ p, depth, stripe, relevant, current, status, ready, onOpen, onOpenAgent, children }: PrRowProps) {
  const style = depth ? ({ "--depth": depth } as CSSProperties) : undefined;
  return (
    <li className={stripe ? "stripe" : undefined} title={p.title}>
      <button
        className={relevant ? "item pr relevant" : "item pr"}
        style={style}
        aria-current={current ? "true" : undefined}
        onClick={onOpen}
      >
        {ready && <span className="gutter"><Dot kind="ready" /></span>}
        {children}
      </button>
      {status && <PrStatusLine status={status} depth={depth} onOpenAgent={onOpenAgent} />}
    </li>
  );
}

// "Show all" while pull requests I am not involved in are left out, "Show fewer" once they are listed.
function PrListFoot({ arranged, all, onToggle }: { arranged: ArrangedPrs; all: boolean; onToggle: () => void }) {
  return arranged.hasOthers ? <ShowAllButton all={all} gap={arranged.markGap} onClick={onToggle} /> : null;
}

type PrListProps = {
  rows: { pr: FolderPr; depth: number; heading?: string; repo?: string }[];
  arranged: ArrangedPrs;
  grouping: PrGrouping;
  pre: (cwd: string) => string;
  isOpen: (p: FolderPr) => boolean;
  relevant: (p: FolderPr) => boolean;
  rowKey: string;
  onView: (v: View) => void;
  onWorker?: (id: number) => void;
  workers: Worker[];
  verdicts: Verdicts;
  commented: Record<string, number[] | string>;
  children: ReactNode;
};

function PrList({ rows, arranged, grouping, pre, isOpen, relevant, rowKey, onView, onWorker, workers, verdicts, commented, children }: PrListProps) {
  return (
    <ul>
      {rows.flatMap(({ pr: p, depth, heading, repo }, i) => [
        ...(startsRepo(rows, i)
          ? [
              <li key={`repo:${repo}`} className="item pr-branch pr-repo" title={repo}>
                <span className="label">{repo}</span>
              </li>,
            ]
          : []),
        ...(startsGroup(rows, i)
          ? [
              <li key={`heading:${repo}/${heading}`} className={`item pr-branch${repo === undefined ? "" : " pr-group"}`} title={heading}>
                <span className="label">{heading}</span>
              </li>,
            ]
          : []),
        <PrRow
          key={prKey(p)}
          p={p}
          depth={depth}
          stripe={i % 2 === 1}
          relevant={relevant(p)}
          current={isOpen(p)}
          status={prStatus(p, workOn(workers, p.headRefName))}
          ready={arranged.ready(p)}
          onOpen={() => onView({ session: rowKey, pr: p.number, cwd: p.cwd })}
          onOpenAgent={(item) => onWorker?.(item)}
        >
          <PrMark p={p} agents={workOn(workers, p.headRefName)} gap={arranged.markGap} />
          <span className="label">{`${grouping === "branch" ? pre(p.cwd) : ""}#${p.number} ${p.headRefName}`}</span>
          <PrBadges p={p} workers={workers} verdicts={verdicts} commented={isCommentedOn(commented, p)} />
        </PrRow>,
      ])}
      {children}
    </ul>
  );
}

type PullRequestsGroupProps = {
  project: string;
  cwds: string[];
  pre: (cwd: string) => string;
  open: boolean;
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
  onWorker?: (id: number) => void;
  workers: Worker[];
  verdicts: Verdicts;
  worktreePrsOnly: boolean;
  prs: FolderPr[] | undefined;
  prHere: SharedRowProps["prHere"];
  repoList: FolderRepo[];
  repoErrors: string[];
  polls: PullRequestPolls;
  relevant: (p: FolderPr) => boolean;
  commented: Record<string, number[] | string>;
};

// The Pull requests group: the folders' pull requests, grouped as chosen on its heading.
function PullRequestsGroup(props: PullRequestsGroupProps) {
  const { project, open, workers, repoList, polls, relevant } = props;
  const [prsAll, setPrsAll] = useState(false);
  const [grouping, setGrouping] = usePrGrouping(project);
  // Leaving the session (another session, another project, or folding this one) folds the list back.
  useEffect(() => {
    if (open) return;
    setPrsAll(false);
  }, [open]);
  const isOpen = makeOpenPrTest(props.view, props.rowKey);
  const filtered = props.worktreePrsOnly && repoList.length > 0;
  // A pull request another project's queue item is on is listed there, unless it is the one open here.
  const prs = props.prs?.filter((p) => props.prHere(p.cwd, p) || isOpen(p));
  const arranged = arrangePrs({ prs, filtered, relevant, isOpen, all: prsAll, grouping, cwds: props.cwds, workers });
  const loaded = repoList.length > 0;
  return (
    // Always rendered, so collapsing it also hides a folder's error or the loading note.
    <Group
      project={project}
      text="Pull requests"
      icon={<PullIcon />}
      fetches={polls.prsFetch}
      busy={polls.prsBusy}
      count={arranged.count}
      dot={arranged.dot}
      action={<GroupingSelect grouping={grouping} onChoose={setGrouping} />}
    >
      <PrNotes loaded={loaded} repoErrors={props.repoErrors} polls={polls} pre={props.pre} />
      {loaded && arranged.visible && (
        <PrList {...props} rows={arranged.visible} arranged={arranged} grouping={grouping} isOpen={isOpen}>
          <PrListFoot arranged={arranged} all={prsAll} onToggle={() => setPrsAll(!prsAll)} />
        </PrList>
      )}
    </Group>
  );
}

// Working tree and context rows whose file tree is shown, by path: a row's label toggles its tree.
function useFileTrees(project: string, rowKey: string, view: View | null, onView: (v: View) => void): FileTrees {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const current = view?.session === rowKey && view.tree ? view.file : undefined;
  const expandLabel = (path: string, name: ReactNode) => {
    const on = expanded.has(path);
    const label = `${on ? "Hide" : "Show"} the files in ${baseName(path)}`;
    return (
      <button
        className="label toggle"
        aria-expanded={on}
        aria-label={label}
        title={label}
        onClick={(e) => {
          e.stopPropagation();
          setExpanded(toggled(expanded, path));
        }}
      >
        {name}
      </button>
    );
  };
  const fileTree = (path: string) =>
    expanded.has(path) && (
      <li key={`${path}\nfiles`}>
        <FileTree project={project} dir={path} depth={1} current={current} onOpen={(file, name) => onView({ session: rowKey, file, label: name, tree: true })} />
      </li>
    );
  return { expandLabel, fileTree };
}

const describeWorkerWait = (w: Worker) =>
  w.state === "talking" || w.agent_asking ? "Waiting for your reply" : w.state === "checks" ? "Waiting for checks" : "Waiting";

// The Agents group's dot: pulsing red while one is blocked, red while one asks, blue while one has something unread.
const pickAgentsDot = (running: Worker[], unread: Set<string>) =>
  running.some((w) => w.agent_blocked)
    ? "blocked"
    : running.some((w) => w.agent_asking)
      ? "asking"
      : running.some((w) => unread.has(unreadKey.worker(w.id)))
        ? "unread"
        : undefined;

function EndWorkerButton({ w, onEnd }: { w: Worker; onEnd?: (w: Worker) => void }) {
  const talking = w.state === "talking";
  return (
    <button
      className="remove"
      aria-label={talking ? `End the conversation ${w.label}` : `End the worker on ${w.label}`}
      title={talking ? "End this conversation" : "End this worker; its item goes to Stopped"}
      onClick={() => onEnd?.(w)}
    >
      <TrashIcon />
    </button>
  );
}

type RenameWorker = (w: Worker, name: string) => Promise<string | null>;

type WorkerRowProps = {
  w: Worker;
  unread: boolean;
  selected: boolean;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
};

// A queue worker, from Harness's own record of each item's pane and transcript. Double-clicking a conversation's row
// renames it in place, as double-clicking a project's name does.
function WorkerRow({ w, unread, selected, onWorker, onEndWorker, onRenameWorker }: WorkerRowProps) {
  const [renaming, setRenaming] = useState(false);
  const renameFocus = useRefocus();

  function stopRenaming() {
    renameFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <li className="agent-row">
        <NameField
          id={`rename-worker-${w.id}`}
          label="Conversation name"
          initial={w.label}
          onSubmit={async (name) => {
            // Double-clicking opens the field only with onRenameWorker.
            const err = await onRenameWorker!(w, name);
            if (!err) stopRenaming();
            return err;
          }}
          onCancel={stopRenaming}
        />
      </li>
    );
  return (
    <li className="agent-row">
      <AgentLine
        name={w.label}
        intent={w.step ?? undefined}
        working={w.agent_working}
        kind={w.state === "talking" ? <ConversationIcon /> : <AgentIcon label="Worker" number={w.agent_number ?? undefined} name={w.agent_name} />}
        mark={w.waiting ? <SadPanda reason={w.waiting} /> : undefined}
        waiting={!w.agent_working}
        waitingLabel={describeWorkerWait(w)}
        dot={<><AgentDot asking={w.agent_asking} blocked={w.agent_blocked} />{unread && <Dot kind="unread" />}</>}
        selected={selected}
        onSelect={() => onWorker?.(w.id)}
        onDoubleClick={w.state === "talking" && onRenameWorker ? () => setRenaming(true) : undefined}
        lineRef={renameFocus.ref}
      />
      <PreviewButtons urls={w.agent_previews} />
      {w.worker_pane && <EndWorkerButton w={w} onEnd={onEndWorker} />}
    </li>
  );
}

type AgentsGroupProps = {
  project: string;
  running: Worker[];
  fetches: number;
  busy: boolean;
  unread: Set<string>;
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  holdsTree: (path: string | null) => boolean;
  trees: FileTrees;
};

function AgentsGroup({ project, running, fetches, busy, unread, openWorker, onWorker, onEndWorker, onRenameWorker, holdsTree, trees }: AgentsGroupProps) {
  const ordered = [...running.filter((w) => w.state !== "talking"), ...running.filter((w) => w.state === "talking")];
  return (
    <Group project={project} text="Agents" icon={<AgentIcon />} fetches={fetches} busy={busy} count={running.length} dot={pickAgentsDot(running, unread)}>
      <ul>
        {ordered.map((w) => (
          <Fragment key={`worker-${w.id}`}>
            <WorkerRow w={w} unread={unread.has(unreadKey.worker(w.id))} selected={openWorker === w.id} onWorker={onWorker} onEndWorker={onEndWorker} onRenameWorker={onRenameWorker} />
            {holdsTree(w.worktree) && [
              <li key="tree" className="item tree nested-tree" title={w.worktree!} style={{ viewTransitionName: moveName(w.worktree!) }}>
                {trees.expandLabel(w.worktree!, baseName(w.worktree!))}
              </li>,
              trees.fileTree(w.worktree!),
            ]}
          </Fragment>
        ))}
      </ul>
    </Group>
  );
}

function ProjectContextGroup({
  project,
  contexts,
  folderRepos,
  trees,
  onAdd,
  onRemove,
}: {
  project: string;
  contexts: string[];
  folderRepos: Record<string, string>;
  trees: FileTrees;
  onAdd?: () => void;
  onRemove?: (path: string) => void;
}) {
  return (
    <Group
      project={project}
      text="Project context"
      icon={<ContextIcon />}
      fetches={0}
      busy={false}
      count={contexts.length}
      action={
        onAdd && (
          <button className="add" aria-label="Add project context" title="Add project context" onClick={onAdd}>
            +
          </button>
        )
      }
    >
      <ul>
        {contexts.flatMap((f) => {
          const name = folderRepos[f] ?? baseName(f);
          const label = `Remove ${name} from this project's context (the folder stays on disk)`;
          return [
            <li key={f} className="item tree" title={f}>
              {trees.expandLabel(f, name)}
              <button className="remove" aria-label={label} title={label} onClick={() => onRemove?.(f)}>
                <TrashIcon />
              </button>
            </li>,
            trees.fileTree(f),
          ];
        })}
      </ul>
    </Group>
  );
}

function FileButton({ label, nested, current, onOpen }: { label: string; nested: boolean; current: boolean; onOpen: () => void }) {
  return (
    <button className={nested ? "item file nested" : "item file"} aria-current={current ? "true" : undefined} onClick={onOpen}>
      <span className="label">{label}</span>
    </button>
  );
}

type FilesGroupProps = {
  project: string;
  fetches: number;
  busy: boolean;
  count: number | undefined;
  blocks: FileBlock[];
  cwds: string[];
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
  onAddFile?: () => void;
  onRemoveFile?: (path: string) => void;
};

function ImportantFilesGroup({ project, fetches, busy, count, blocks, cwds, rowKey, view, onView, onAddFile, onRemoveFile }: FilesGroupProps) {
  const currentFile = view?.session === rowKey ? view.file : undefined;
  return (
    <Group
      project={project}
      text="Important files"
      icon={<FileIcon />}
      fetches={fetches}
      busy={busy}
      count={count}
      action={
        onAddFile && (
          <button className="add" aria-label="Add an important file" title="Add an important file" onClick={onAddFile}>
            +
          </button>
        )
      }
    >
      <ul>
        {blocks.flatMap((b) => [
          b.heading && (
            <li key={`h${b.heading}`} className="file-context">
              {b.heading}
            </li>
          ),
          ...b.found.map((f) => (
            <li key={f.path} title={f.path}>
              <FileButton label={f.label} nested={!!b.heading} current={currentFile === f.path} onOpen={() => onView({ session: rowKey, file: f.path, label: f.label, cwd: f.cwd })} />
            </li>
          )),
          ...b.added.map((f) => (
            <li key={f.path} className="artifact-row" title={f.path}>
              <FileButton label={f.label} nested={!!b.heading} current={currentFile === f.path} onOpen={() => onView({ session: rowKey, file: f.path, label: f.label, cwd: f.cwd ?? cwds[0] })} />
              <button
                className="remove"
                aria-label={`Remove ${f.label} from important files (the file stays on disk)`}
                title={`Remove ${f.label} from important files (the file stays on disk)`}
                onClick={() => onRemoveFile?.(f.path)}
              >
                <TrashIcon />
              </button>
            </li>
          )),
        ])}
      </ul>
    </Group>
  );
}

function ArtifactsGroup({ project, sessionId, open, rowKey, view, onView }: { project: string; sessionId: string | null | undefined; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void }) {
  // Relaxed: a first scan reads the whole transcript, and artifacts are published rarely.
  const [artifactsResult, artifactsFetches, artifactsBusy] = usePoll<{ title: string; url: string }[]>("session_artifacts", sessionId ?? "", open && !!sessionId, 15000);
  const artifacts = Array.isArray(artifactsResult) ? artifactsResult : [];
  const currentArtifact = view?.session === rowKey ? view.artifact : undefined;
  return (
    <Group project={project} text="Artifacts" icon={<ArtifactIcon />} fetches={artifactsFetches} busy={artifactsBusy} count={Array.isArray(artifactsResult) ? artifacts.length : undefined}>
      <ul>
        {artifacts.map((a) => (
          <li key={a.url} className="artifact-row" title={a.url}>
            <button
              className="item artifact"
              aria-current={currentArtifact === a.url ? "true" : undefined}
              // A phone has no artifact webview (see open_artifact in main.rs), so it opens the page in its browser.
              onClick={() => (isRemote ? invoke("open_url", { url: a.url }) : onView({ session: rowKey, artifact: a.url, label: a.title }))}
            >
              <span className="label">{a.title}</span>
            </button>
            <button className="remove" aria-label="Open in browser" title="Open in browser" onClick={() => invoke("open_url", { url: a.url })}>
              <ExternalIcon />
            </button>
          </li>
        ))}
      </ul>
    </Group>
  );
}

// The pull request row stands for its branch; while pull requests load or fail, all branches show.
// shortcut: a pull request from a fork with the same branch name also hides the local branch.
const listBranches = (repoList: FolderRepo[]) =>
  repoList.flatMap((r) => r.branches.filter((b) => !prCache.get(r.cwd)?.some((p) => p.headRefName === b.name)).map((b) => ({ cwd: r.cwd, name: b.name })));

// The main area showing the diff of `file` on branch `name` of the repository at `cwd`.
const branchFileView = (rowKey: string, cwd: string, name: string, file: ChangedFile): View => ({
  session: rowKey,
  cwd,
  branch: name,
  file: file.path,
  from: file.status === "renamed" ? file.from : undefined,
  label: `${baseName(file.path)} on ${name}`,
});

type BranchRowsProps = { branches: { cwd: string; name: string }[]; pre: (cwd: string) => string; rowKey: string; view: View | null; onView: (v: View) => void };

// The Branches group's rows: a branch's name shows or hides the files it changed; a file shows its diff in the main area.
function BranchRows({ branches, pre, rowKey, view, onView }: BranchRowsProps) {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  return (
    <ul>
      {branches.flatMap(({ cwd, name }) => {
        const key = formatBranchKey(cwd, name);
        const on = expanded.has(key);
        const label = `${on ? "Hide" : "Show"} the files changed on ${name}`;
        const current = view?.session === rowKey && view.cwd === cwd && view.branch === name ? view.file : undefined;
        return [
          <li key={key} className="item branch" title={name}>
            <button className="label toggle" aria-expanded={on} aria-label={label} title={label} onClick={() => setExpanded(toggled(expanded, key))}>
              {`${pre(cwd)}${name}`}
            </button>
          </li>,
          on && (
            <li key={`${key}\nfiles`}>
              <BranchFileTree
                cwd={cwd}
                branch={name}
                current={current}
                onOpen={(f) => onView(branchFileView(rowKey, cwd, name, f))}
              />
            </li>
          ),
        ];
      })}
    </ul>
  );
}

// A free slot of the pool stays on disk for its build folders but is not listed; a held one shows its holder's branch.
// The triage copy is never listed.
const findTreeHolder = (workers: Worker[], path: string) => workers.find((i) => i.worktree === path);
const listShownTrees = (r: FolderRepo, workers: Worker[]) =>
  r.worktrees.filter((w) => !isTriageCopy(w.path) && (!isSlot(w.path) || findTreeHolder(workers, w.path)));
// A count shows once every folder has answered (an error lists no rows), not from the first one alone.
const countOnceKnown = (known: boolean, n: number) => (known ? n : undefined);

// Whether a working tree shows under its agent: Working trees is collapsed and the tree is listed there.
function makeHeldTreeTest(treesShut: boolean, repoList: FolderRepo[], workers: Worker[]) {
  return (path: string | null) => treesShut && !!path && repoList.some((r) => listShownTrees(r, workers).some((t) => t.path === path));
}

// With several folders, each folder's trees sit under its name.
function renderTreeRows(repoList: FolderRepo[], multi: boolean, workers: Worker[], trees: FileTrees) {
  return repoList.flatMap((r) => {
    const listed = listShownTrees(r, workers);
    return [
      ...(multi && listed.length ? [<li key={"th" + r.cwd} className="file-context">{baseName(r.cwd)}</li>] : []),
      ...listed.flatMap((w) => [
        <li key={w.path} className={multi ? "item tree nested" : "item tree"} title={w.path} style={{ viewTransitionName: moveName(w.path) }}>
          {trees.expandLabel(w.path, treeLabel(w, findTreeHolder(workers, w.path)))}
        </li>,
        trees.fileTree(w.path),
      ]),
    ];
  });
}

type SessionPanelProps = {
  workers?: Worker[];
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  // Keys (`unreadKey`) of what the user has not opened, for the blue dots.
  unread: Set<string>;
  // Its project's id, for the groups' collapsed state.
  project: string;
  // None for the project row.
  session?: Session;
  rowKey: string;
  // The project's project contexts, listed for the project row.
  projectContexts?: string[];
  onAddContexts?: () => void;
  onRemoveProjectContext?: (path: string) => void;
  // The files added under Important files, listed after the ones found in the folders.
  addedFiles?: string[];
  onAddFile?: () => void;
  onRemoveFile?: (path: string) => void;
  cwds: string[];
  open: boolean;
  worktreePrsOnly: boolean;
  // Whether Dependabot's pull requests in the repository at a folder count as ones I am involved in.
  dependabotPrs: (cwd: string) => boolean;
  sessionsFetches: number;
  sessionsBusy: boolean;
  view: View | null;
  onView: (v: View) => void;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  prHere: SharedRowProps["prHere"];
};

function SessionPanel(props: SessionPanelProps) {
  const { project, session, rowKey, projectContexts, cwds, open, view, onView, workers = [] } = props;
  const multi = cwds.length > 1;
  const pre = (cwd: string) => (multi ? `${baseName(cwd)} ` : "");
  const [repos, repoFetches, repoBusy] = usePolls<Repo>("git_repo", cwds, open, 5000);
  const { repoList, repoErrors } = splitRepos(repos, cwds, pre);
  const prs = readCachedPrs(cwds);
  const folderRepos = useFolderRepos(projectContexts);
  // The pull request poll outlives this render; it reads the latest test through the ref.
  const relevantRef = useRef<(p: FolderPr) => boolean>(() => false);
  const polls = usePullRequestPolls(cwds, open, props.onPrs, relevantRef, pre);
  const [filesBy, filesFetches, filesBusy] = usePolls<{ label: string; path: string }[]>("markdown_files", cwds, open, 5000);
  const files = collectFoundFiles(filesBy, cwds);
  const addedRows = listAddedFiles(props.addedFiles, files, cwds);
  // Searched once a minute, not with every pull request fetch: each search costs a point of GitHub's
  // GraphQL budget, and that list already polls every 5 s.
  const [commented] = usePolls<number[]>("commented_pull_requests", cwds, open, 60000);
  // Also with the option off, a relevant pull request's title wraps instead of being cut off.
  const relevant = makeRelevanceTest(repoList, commented, props.dependabotPrs);
  relevantRef.current = relevant;
  const verdicts = useVerdicts();
  useEffect(() => repoList.forEach((r) => setWorktrees(r.cwd, r.worktrees)), [repos]);
  // An item waiting on checks whose worker Harness closed has no agent to show or message.
  const running = workers.filter((w) => w.worker_pane);
  const reposKnown = cwds.every((cwd) => cwd in repos);
  const filesKnown = cwds.every((cwd) => cwd in filesBy);
  const branches = listBranches(repoList);
  const trees = useFileTrees(project, rowKey, view, onView);
  const worktreeCount = repoList.reduce((n, r) => n + listShownTrees(r, workers).length, 0);
  // While Working trees is collapsed, each held tree shows under its agent instead.
  const treesShut = useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(`${project}/Working trees`));

  return (
    <div className="slide" data-open={open} inert={!open}>
      <div className="panel">
        {session?.cold && <p className="muted">{coldNote(session.cold)}</p>}
        <PullRequestsGroup
          project={project}
          cwds={cwds}
          pre={pre}
          open={open}
          rowKey={rowKey}
          view={view}
          onView={onView}
          onWorker={props.onWorker}
          workers={workers}
          verdicts={verdicts}
          worktreePrsOnly={props.worktreePrsOnly}
          prs={prs}
          prHere={props.prHere}
          repoList={repoList}
          repoErrors={repoErrors}
          polls={polls}
          relevant={relevant}
          commented={commented}
        />
        <AgentsGroup
          project={project}
          running={running}
          fetches={props.sessionsFetches}
          busy={props.sessionsBusy}
          unread={props.unread}
          openWorker={props.openWorker}
          onWorker={props.onWorker}
          onEndWorker={props.onEndWorker}
          onRenameWorker={props.onRenameWorker}
          holdsTree={makeHeldTreeTest(treesShut, repoList, workers)}
          trees={trees}
        />
        {projectContexts && <ProjectContextGroup project={project} contexts={projectContexts} folderRepos={folderRepos} trees={trees} onAdd={props.onAddContexts} onRemove={props.onRemoveProjectContext} />}
        <ImportantFilesGroup
          project={project}
          fetches={filesFetches}
          busy={filesBusy}
          count={countOnceKnown(filesKnown, files.length + addedRows.length)}
          blocks={groupFilesByFolder(multi, cwds, files, addedRows)}
          cwds={cwds}
          rowKey={rowKey}
          view={view}
          onView={onView}
          onAddFile={props.onAddFile}
          onRemoveFile={props.onRemoveFile}
        />
        <ArtifactsGroup project={project} sessionId={session?.sessionId} open={open} rowKey={rowKey} view={view} onView={onView} />
        <Group project={project} text="Branches" icon={<BranchIcon />} fetches={repoFetches} busy={repoBusy} count={countOnceKnown(reposKnown, branches.length)}>
          <BranchRows branches={branches} pre={pre} rowKey={rowKey} view={view} onView={onView} />
        </Group>
        <Group project={project} text="Working trees" icon={<TreeIcon />} fetches={repoFetches} busy={repoBusy} count={countOnceKnown(reposKnown, worktreeCount)}>
          <ul className={multi ? "nested-trees" : undefined}>{renderTreeRows(repoList, multi, workers, trees)}</ul>
        </Group>
      </div>
    </div>
  );
}

// Resolves to null on success, or the error message to show.
type Submit = (name: string) => Promise<string | null>;

// What a key in the name field does: Enter (outside an input method's composing) saves, Escape cancels.
function readNameKey(e: KeyboardEvent<HTMLInputElement>): "submit" | "cancel" | undefined {
  if (e.key === "Enter" && !e.nativeEvent.isComposing) return "submit";
  if (e.key === "Escape") return "cancel";
}

// An empty name, or the one the field started with, is not worth saving.
function isUnchangedName(value: string, initial: string) {
  const name = value.trim();
  return !name || name === initial;
}

// The input's attributes that point at the error below it, while there is one.
const describeError = (error: string | null, errorId: string) => (error ? { "aria-invalid": true, "aria-describedby": errorId } : {});

function NameError({ id, error }: { id: string; error: string | null }) {
  if (!error) return null;
  return (
    <p id={id} className="error">
      {error}
    </p>
  );
}

function NameField({
  id,
  label,
  initial = "",
  onSubmit,
  onCancel,
}: {
  id: string;
  label: string;
  initial?: string;
  onSubmit: Submit;
  onCancel: () => void;
}) {
  const [value, setValue] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const errorId = `${id}-error`;
  // Set once Enter, Escape or a blur has acted, so the blur that follows (or the unmount) does not act again.
  const done = useRef(false);

  async function submit() {
    done.current = true;
    const err = await onSubmit(value);
    if (err) done.current = false;
    setError(err);
  }

  function cancel() {
    done.current = true;
    onCancel();
  }

  async function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    const action = readNameKey(e);
    if (!action) return;
    e.preventDefault();
    if (action === "cancel") cancel();
    else if (!done.current) await submit();
  }

  // Clicking out saves, unless the name is empty or unchanged; then the field just closes.
  function onBlur() {
    // The window losing focus (switching apps) is not clicking out; the field keeps its edit.
    if (done.current || !document.hasFocus()) return;
    if (isUnchangedName(value, initial)) cancel();
    else submit();
  }

  return (
    <div className="field">
      <input
        id={id}
        autoFocus
        aria-label={label}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={onKeyDown}
        onBlur={onBlur}
        onFocus={(e) => e.target.select()}
        {...describeError(error, errorId)}
      />
      <NameError id={errorId} error={error} />
    </div>
  );
}

const waitingLabel = ({ questions, prs, blocked }: { questions: number; prs: number; blocked: boolean }) =>
  `${plural(questions + prs, "thing", "things")} waiting for you: ${[
    questions && plural(questions, "question", "questions"),
    prs && plural(prs, "pull request ready to merge", "pull requests ready to merge"),
  ]
    .filter(Boolean)
    .join(", ")}${blocked ? "; an agent has stopped until you act" : ""}`;

const unreadLabel = (n: number) => `${plural(n, "thing", "things")} you have not opened`;
const queueLabel = (n: number) => `${n} ${n === 1 ? "item is" : "items are"} in the queue`;

// On a pull request's row: it waits for deklonk item `item`; a click opens the item, not the pull request.
function DeklonkMark({ item }: { item: number }) {
  const label = `Waiting for its deklonk ticket #${item}`;
  return (
    <span
      className="deklonk-mark"
      title={label}
      aria-label={label}
      role="link"
      onClick={(e) => {
        e.stopPropagation();
        openLink(`${QUEUE_LINK}${item}`);
      }}
    >
      #{item}
    </span>
  );
}

// A project row's class: "row", with its drag class while a project is dragged.
const rowClass = (dragClass?: string) => (dragClass ? `row ${dragClass}` : "row");

// Whether a key press on a project's row opens its actions menu: the context menu key, or Shift+F10.
const opensMenu = (e: KeyboardEvent) => e.key === "ContextMenu" || (e.shiftKey && e.key === "F10");

// The counts and marks after a project's name: things waiting, things unread, queued items, production quality,
// and the account tag.
function NameBadges({
  waiting,
  unreadCount,
  queue,
  productionQuality,
  accountTag,
}: {
  waiting: { questions: number; prs: number; blocked: boolean };
  unreadCount: number;
  queue: number;
  productionQuality: boolean;
  accountTag: [string, string] | null;
}) {
  return (
    <>
      {waiting.questions + waiting.prs > 0 ? (
        <span className={waiting.blocked ? "waiting blocked" : "waiting"} role="img" aria-label={waitingLabel(waiting)} title={waitingLabel(waiting)}>
          {waiting.questions + waiting.prs}
        </span>
      ) : waiting.blocked ? (
        // Nothing to count, but an agent has stopped on an error: the pulse alone.
        <Dot kind="blocked" label="An agent has stopped until you act" />
      ) : null}
      {unreadCount > 0 && (
        <span className="waiting unread" role="img" aria-label={unreadLabel(unreadCount)} title={unreadLabel(unreadCount)}>
          {unreadCount > 9 ? "9+" : unreadCount}
        </span>
      )}
      {queue > 0 && (
        <span className="queue-count" role="img" aria-label={queueLabel(queue)} title={queueLabel(queue)}>
          {queue}
        </span>
      )}
      {productionQuality && (
        <span className="fable" role="img" aria-label="Production quality">
          💪
        </span>
      )}
      {accountTag && (
        <span className="account-tag" title={accountTag[1]}>
          {accountTag[0]}
        </span>
      )}
    </>
  );
}

// Arrow keys, Home and End move focus through the menu's items, wrapping at the ends; Escape calls `onEscape`. Other
// keys pass through.
function moveMenuFocus(e: KeyboardEvent, menu: HTMLDivElement, onEscape: () => void) {
  const items = [...menu.querySelectorAll("button")];
  const i = items.indexOf(document.activeElement as HTMLButtonElement);
  const move: Record<string, number> = {
    ArrowDown: (i + 1) % items.length,
    ArrowUp: (i - 1 + items.length) % items.length,
    Home: 0,
    End: items.length - 1,
  };
  if (e.key in move) items[move[e.key]].focus();
  else if (e.key === "Escape") onEscape();
  else return;
  e.preventDefault();
  e.stopPropagation();
}

// Covers the window behind a menu and takes every click and right-click outside it, only to call `onDismiss`.
function MenuBackdrop({ onDismiss }: { onDismiss: () => void }) {
  return (
    <div
      className="menu-backdrop"
      onMouseDown={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onClick={(e) => {
        e.stopPropagation();
        onDismiss();
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onDismiss();
      }}
    />
  );
}

// One item of a project's actions menu. While `busy` it is aria-disabled and a click does nothing.
function MenuAction({ label, busy, onChoose }: { label: string; busy: boolean; onChoose: () => void }) {
  return (
    <button role="menuitem" tabIndex={-1} aria-disabled={busy || undefined} onClick={() => !busy && onChoose()}>
      {label}
    </button>
  );
}

// A project's actions menu, fixed to the right of the sidebar at the row's top: the sidebar's list scrolls and so
// clips. It is placed once on opening; scrolling the sidebar or resizing the window closes it. A backdrop takes every
// click outside it, the menu button's included, and only closes the menu. While `busy`, a command runs on the project:
// the items are aria-disabled, not disabled, so the focused item keeps focus and the arrow keys still move through them.
function ProjectMenu({
  name,
  automatic,
  busy,
  trigger,
  actions,
  onToggleAutomatic,
  onClose,
}: {
  name: string;
  automatic: boolean;
  busy: boolean;
  trigger: RefObject<HTMLButtonElement | null>;
  // Each item's label and what it does once the menu has closed.
  actions: [string, () => void][];
  onToggleAutomatic: () => void;
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);

  // Closes the menu and puts focus back on the menu button.
  function closeAndRefocus() {
    onClose();
    trigger.current?.focus();
  }

  useLayoutEffect(() => {
    const m = menu.current!;
    const sidebar = trigger.current!.closest(".sidebar")!;
    const top = trigger.current!.parentElement!.getBoundingClientRect().top;
    m.style.left = `${sidebar.getBoundingClientRect().right}px`;
    m.style.top = `${Math.max(0, Math.min(top, window.innerHeight - m.offsetHeight))}px`;
    m.querySelector("button")?.focus();
    sidebar.addEventListener("scroll", onClose, true);
    window.addEventListener("resize", onClose);
    return () => {
      sidebar.removeEventListener("scroll", onClose, true);
      window.removeEventListener("resize", onClose);
    };
    // Placed once, on opening.
  }, []);

  return (
    <>
      <MenuBackdrop onDismiss={closeAndRefocus} />
      <div
        ref={menu}
        role="menu"
        aria-label={`Actions for ${name}`}
        aria-busy={busy || undefined}
        className="menu"
        onKeyDown={(e) => moveMenuFocus(e, menu.current!, closeAndRefocus)}
        // Mousedown would blur the menu (WebKit does not focus a clicked button), so keep focus where it is.
        onMouseDown={(e) => e.preventDefault()}
        // Tab or Shift+Tab out of the menu, or the window losing focus, closes it.
        onBlur={(e) => {
          if (!menu.current?.contains(e.relatedTarget as Node | null)) onClose();
        }}
      >
        {actions.map(([label, action]) => (
          <MenuAction
            key={label}
            label={label}
            busy={busy}
            onChoose={() => {
              onClose();
              action();
            }}
          />
        ))}
        <hr />
        <button
          role="menuitemcheckbox"
          aria-checked={automatic}
          aria-disabled={busy || undefined}
          tabIndex={-1}
          title="Move to the next Claude account when one reaches its switch threshold"
          onClick={(e) => {
            if (!busy) onToggleAutomatic();
            e.currentTarget.focus();
          }}
        >
          Automatic account switching
          <span className="switch" aria-hidden="true" />
        </button>
      </div>
    </>
  );
}

// A session row's name: its session's own, else its folder's, else its cloud session's.
function sessionRowName(r: Row) {
  const own = r.session?.name;
  if (r.old) return own ?? baseName(r.old.path);
  return own ?? (r.cloud ? (r.cloud.path ? `${baseName(r.cloud.path)} (cloud)` : "Cloud session") : "Untitled session");
}

// Why a row with no session shows no state: a cloud session, one starting in tmux, or nothing running.
const noSessionLabel = (r: Row) => (r.cloud ? "Cloud session" : r.tmux ? "Starting" : "Not running");

// The folder or cloud session path a row stands for, for its tooltip; undefined for neither.
const rowPath = (row: Row) => (row.old ?? row.cloud)?.path || undefined;

// A session row's dots: its session is blocked or asks something, and the user has not opened it.
function SessionDots({ row, unread }: { row: Row; unread: Set<string> }) {
  return (
    <>
      <AgentDot asking={!!row.session?.asking} blocked={row.session?.blocked} />
      {unread.has(unreadKey.session(row.key)) && <Dot kind="unread" />}
    </>
  );
}

// Whether `view` shows row `key` itself, not one of its pull requests, files or artifacts.
const showsRow = (view: View | null, key: string) =>
  view?.session === key && view.pr === undefined && view.file === undefined && view.artifact === undefined;

// A project's name, which opens the project or folds its list, with its counts after it; a double click or F2 turns it
// into a field that renames the project.
function ProjectName({
  project,
  selected,
  collapsed,
  expandable,
  describedBy,
  onClick,
  onRename,
  children,
}: {
  project: Project;
  selected: boolean;
  collapsed: boolean;
  // Whether the project has a list under its name to fold.
  expandable: boolean;
  describedBy: string | undefined;
  onClick: () => void;
  onRename: Submit;
  children: ReactNode;
}) {
  const [renaming, setRenaming] = useState(false);
  const nameFocus = useRefocus();

  function stopRenaming() {
    nameFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <NameField
        id={`rename-${project.id}`}
        label="Project name"
        initial={project.name}
        onSubmit={async (name) => {
          const err = await onRename(name);
          if (!err) stopRenaming();
          return err;
        }}
        onCancel={stopRenaming}
      />
    );
  return (
    <button
      ref={nameFocus.ref}
      className="name"
      aria-current={selected ? "true" : undefined}
      aria-expanded={selected && expandable ? !collapsed : undefined}
      aria-describedby={describedBy}
      onClick={onClick}
      onDoubleClick={() => setRenaming(true)}
      onKeyDown={(e) => {
        if (e.key === "F2") {
          e.preventDefault();
          setRenaming(true);
        }
      }}
    >
      {project.paused && <PauseIcon label="Queue paused: no new item starts" className="paused-icon" />}
      {project.name}
      {children}
    </button>
  );
}

// The project's estimated share of the Claude account's 5-hour and weekly limits, as two bars; nothing without one.
function UsageBars({ usage }: { usage: [number, number] | null }) {
  if (!usage) return null;
  return (
    <div className="usage-bars" role="img" aria-label={usageText(usage)} title={usageText(usage)}>
      {usage.map((u, i) => (
        <div key={i}>
          <span style={{ width: `${Math.min(100, u)}%` }} />
        </div>
      ))}
    </div>
  );
}

// A session row's line: its name and state, its dots, and for a folder its address to copy.
function SessionLine({
  row,
  selected,
  open,
  unread,
  onSelect,
}: {
  row: Row;
  selected: boolean;
  open: boolean;
  unread: Set<string>;
  onSelect: () => void;
}) {
  const session = row.session;
  return (
    <div className="row-line" title={rowPath(row)}>
      <AgentLine
        name={sessionRowName(row)}
        working={!!session?.working}
        fable={!!session?.fable}
        mark={session ? undefined : <span className="ring" role="img" aria-label={noSessionLabel(row)} />}
        dot={<SessionDots row={row} unread={unread} />}
        selected={selected}
        expanded={session ? open : undefined}
        onSelect={onSelect}
      />
      <PreviewButtons urls={session?.previews} />
      {row.old && <CopyAddressButton path={row.old.path} />}
    </div>
  );
}

type SharedRowProps = {
  project: Project;
  view: View | null;
  onView: (v: View) => void;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  // Whether the project lists the pull request (prHere.ts).
  prHere: (cwd: string, pr: PullRequest) => boolean;
  unread: Set<string>;
  worktreePrsOnly: boolean;
  sessionsFetches: number;
  sessionsBusy: boolean;
};

// The rows under a project: the project's own lists, then each session or folder row.
function ProjectSessions({
  rows,
  open,
  workers,
  openWorker,
  onWorker,
  onEndWorker,
  onRenameWorker,
  onAddFile,
  onRemoveFile,
  onAddContexts,
  onRemoveProjectContext,
  hidden,
  onHide,
  ...shared
}: SharedRowProps & {
  rows: Row[];
  // Whether the project's list is open.
  open: boolean;
  // The view whose session panel the user hid; any new view (a later click) shows it again.
  hidden: View | null;
  onHide: (v: View | null) => void;
  workers?: Worker[];
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  onAddFile: () => void;
  onRemoveFile: (path: string) => void;
  onAddContexts: () => void;
  onRemoveProjectContext: (path: string) => void;
}) {
  const { project, view } = shared;
  return (
    <div className="slide" data-open={open} inert={!open}>
      <ul className="sessions">
        {rows.map((r) =>
          // The project's own row has no line of its own: its lists sit under the project's name, open while it is.
          r.project ? (
            <li key={r.key}>
              <SessionPanel
                project={project.id}
                dependabotPrs={(cwd) => showsDependabot(project, cwd)}
                rowKey={r.key}
                projectContexts={project.project_contexts.map((f) => f.path)}
                onAddContexts={onAddContexts}
                onRemoveProjectContext={onRemoveProjectContext}
                addedFiles={project.files}
                onAddFile={onAddFile}
                onRemoveFile={onRemoveFile}
                cwds={r.cwds}
                open={open}
                worktreePrsOnly={shared.worktreePrsOnly}
                sessionsFetches={shared.sessionsFetches}
                sessionsBusy={shared.sessionsBusy}
                view={view}
                onView={shared.onView}
                onPrs={shared.onPrs}
                prHere={shared.prHere}
                unread={shared.unread}
                workers={workers}
                openWorker={openWorker}
                onWorker={onWorker}
                onEndWorker={onEndWorker}
                onRenameWorker={onRenameWorker}
              />
            </li>
          ) : (
            <SessionRow
              key={r.key}
              row={r}
              open={!!r.session && open && view?.session === r.key && hidden !== view}
              onHide={() => onHide(view)}
              {...shared}
            />
          ),
        )}
      </ul>
    </div>
  );
}

// A session or folder row under a project: its line, and under it the session's panel while it is open.
function SessionRow({ row, open, onHide, ...shared }: SharedRowProps & { row: Row; open: boolean; onHide: () => void }) {
  const { project, view } = shared;
  const session = row.session;
  const selected = showsRow(view, row.key);
  return (
    <li>
      <SessionLine
        row={row}
        selected={selected}
        open={open}
        unread={shared.unread}
        // On the phone the row sits in the drawer over its pane, so a tap always goes to the pane.
        onSelect={() => {
          if (open && selected && !phoneLayout.matches) return onHide();
          shared.onView({ session: row.key });
          focusMessageBox();
        }}
      />
      {session && (
        <SessionPanel
          project={project.id}
          dependabotPrs={(cwd) => showsDependabot(project, cwd)}
          session={session}
          rowKey={row.key}
          cwds={row.cwds}
          open={open}
          worktreePrsOnly={shared.worktreePrsOnly}
          sessionsFetches={shared.sessionsFetches}
          sessionsBusy={shared.sessionsBusy}
          view={view}
          onView={shared.onView}
          onPrs={shared.onPrs}
          prHere={shared.prHere}
          unread={shared.unread}
        />
      )}
    </li>
  );
}

// What shows under a project's row: the error of its last action, then a note.
function RowNotes({ errorId, error, note }: { errorId: string; error: string | null; note: { message: string; error?: true } | null }) {
  return (
    <>
      {error && (
        <p id={errorId} className="error">
          {error}
        </p>
      )}
      {note && <p className={note.error ? "error" : "muted"}>{note.message}</p>}
    </>
  );
}

function ProjectRow({
  project,
  selected,
  rows,
  waiting,
  unread,
  onSelect,
  onRename,
  onArchive,
  onDelete,
  onAddContexts,
  onRemoveProjectContext,
  onAddFile,
  onRemoveFile,
  onConnect,
  onSettings,
  onMetrics,
  worktreePrsOnly,
  sessionsFetches,
  sessionsBusy,
  busy,
  onToggleAutomatic,
  productionQuality,
  accountTag,
  view,
  onView,
  onPrs,
  prHere,
  note,
  workers,
  agentCount = 0,
  openWorker,
  onWorker,
  onEndWorker,
  onRenameWorker,
  dragClass,
}: {
  // Set while a project is dragged in the sidebar: "dragging" on it, "drop-before" or "drop-after" where it will land.
  dragClass?: string;
  view: View | null;
  onView: (v: View) => void;
  // The selected project's queue items being worked on, listed under Agents.
  workers?: Worker[];
  // How many agents and conversations of the project run, shown beside its actions button.
  agentCount?: number;
  openWorker?: number | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  prHere: SharedRowProps["prHere"];
  note: { message: string; error?: true } | null;
  project: Project;
  selected: boolean;
  rows: Row[];
  // Open questions and pull requests ready to merge, and whether an agent of the project is blocked.
  waiting: { questions: number; prs: number; blocked: boolean };
  // Keys (`unreadKey`) of the project's things the user has not opened, for the blue dots and count.
  unread: Set<string>;
  onSelect: () => void;
  onRename: Submit;
  onArchive: () => Promise<string | null>;
  onDelete: () => void;
  // Opens the Add project context dialog, from the Project context +.
  onAddContexts: () => void;
  onRemoveProjectContext: (path: string) => Promise<string | null>;
  onAddFile: () => void;
  onRemoveFile: (path: string) => Promise<string | null>;
  onConnect: () => void;
  onSettings: () => void;
  onMetrics: () => void;
  worktreePrsOnly: boolean;
  sessionsFetches: number;
  sessionsBusy: boolean;
  // A command runs on the project, so its menu's items do nothing until it ends.
  busy: boolean;
  onToggleAutomatic: () => void;
  productionQuality: boolean;
  // Short text and tooltip; see accountTag.
  accountTag: [string, string] | null;
}) {
  const [menuOpen, setMenuOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The view whose session panel the user hid; any new view (a later click) shows it again.
  const [hidden, setHidden] = useState<View | null>(null);
  // A click on the open project's row hides its list; opening another project resets it.
  const [collapsed, setCollapsed] = useState(false);
  useEffect(() => {
    if (!selected) setCollapsed(false);
  }, [selected]);
  const projectSelected = selected && !collapsed;
  const trigger = useRef<HTMLButtonElement>(null);
  const errorId = `row-${project.id}-error`;

  async function showActionError(result: Promise<string | null>) {
    setError(await result);
  }

  const actions: [string, () => void][] = [
    [
      "Add Remote Control session…",
      () => {
        onSelect();
        onConnect();
      },
    ],
    ["Metrics…", onMetrics],
    ["Project settings…", onSettings],
    ["Archive", () => void showActionError(onArchive())],
    ["Delete project…", onDelete],
  ];

  return (
    <li
      className={rowClass(dragClass)}
      data-id={project.id}
      aria-busy={busy || undefined}
      onKeyDown={(e) => {
        if (!opensMenu(e)) return;
        e.preventDefault();
        setMenuOpen(true);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        setMenuOpen(true);
      }}
    >
      <div className="row-main">
        <ProjectName
          project={project}
          selected={selected}
          collapsed={collapsed}
          expandable={rows.length > 0}
          describedBy={error ? errorId : undefined}
          onClick={() => (selected ? setCollapsed((c) => !c) : onSelect())}
          onRename={onRename}
        >
          {/* A pull request row's dot repeats its queue item's, so it is not counted twice. */}
          <NameBadges waiting={waiting} unreadCount={unread.size} queue={project.queue} productionQuality={productionQuality} accountTag={accountTag} />
        </ProjectName>
        {agentCount > 0 && <AgentHeads count={agentCount} summary={`${plural(agentCount, "agent or conversation", "agents and conversations")} running`} />}
        <button
          ref={trigger}
          id={`actions-${project.id}`}
          className="more"
          aria-label={`Actions for ${project.name}`}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          onClick={() => setMenuOpen(true)}
        >
          <Icon>
            <path d="M2 3h8M2 6h8M2 9h8" />
          </Icon>
        </button>
        {menuOpen && (
          <ProjectMenu
            name={project.name}
            automatic={project.automatic}
            busy={busy}
            trigger={trigger}
            actions={actions}
            onToggleAutomatic={onToggleAutomatic}
            onClose={() => setMenuOpen(false)}
          />
        )}
      </div>
      <UsageBars usage={project.usage} />
      {rows.length > 0 && (
        <ProjectSessions
          rows={rows}
          open={projectSelected}
          hidden={hidden}
          onHide={setHidden}
          project={project}
          view={view}
          onView={onView}
          onPrs={onPrs}
          prHere={prHere}
          unread={unread}
          worktreePrsOnly={worktreePrsOnly}
          sessionsFetches={sessionsFetches}
          sessionsBusy={sessionsBusy}
          workers={workers}
          openWorker={openWorker}
          onWorker={onWorker}
          onEndWorker={onEndWorker}
          onRenameWorker={onRenameWorker}
          onAddFile={onAddFile}
          onRemoveFile={(path) => void showActionError(onRemoveFile(path))}
          onAddContexts={() => onAddContexts()}
          onRemoveProjectContext={(path) => void showActionError(onRemoveProjectContext(path))}
        />
      )}
      <RowNotes errorId={errorId} error={error} note={note} />
    </li>
  );
}

export { NameField, ProjectRow };
