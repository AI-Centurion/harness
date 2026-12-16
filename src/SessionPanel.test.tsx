// The session panel under a project or session row, rendered through ProjectRow with Tauri's back end mocked.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { beforeEach, expect, test, vi } from "vitest";
import { readOpen, useQueueState } from "./app/useQueueState";
import { makeItem } from "./mock/fixtures";
import { ProjectRow } from "./project";
import { prCache, type Project, type PullRequest, type QueueItem, type Row, type Session, type View, type Worker } from "./util";

type Handler = (args: any) => unknown;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
function backend(handlers: Record<string, Handler> = {}) {
  const all: Record<string, Handler> = {
    git_repo: () => ({ worktrees: [], branches: [] }),
    pull_requests: () => [],
    markdown_files: () => [],
    commented_pull_requests: () => [],
    pr_verdicts: () => [],
    clean_up_merged: () => null,
    list_queue: () => [],
    list_all_queue: () => [],
    queue_ahead: () => null,
    queue_paused: () => false,
    queue_working_limit: () => [1, 4],
    queue_full_limits: () => ({ agents: null, wip: null, trees: null }),
    ...handlers,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => all[cmd]?.(args)) as typeof invoke);
}

const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);

// Module state (collapsed groups, the told maps) is keyed by project and folder, so each test gets its own.
let n = 0;
let id = "";
const folder = (name: string) => `/t${n}/${name}`;

beforeEach(() => {
  n++;
  id = `proj${n}`;
  prCache.clear();
  localStorage.clear();
  backend();
});

const pr = (number: number, over: Partial<PullRequest> = {}): PullRequest => ({
  number,
  title: `Title ${number}`,
  headRefName: `b${number}`,
  baseRefName: "main",
  url: "",
  state: "OPEN",
  checks: { state: "none", failing: [] },
  involved: true,
  ...over,
});

const worker = (wid: number, over: Partial<Worker> = {}): Worker =>
  ({
    id: wid,
    label: `Worker ${wid}`,
    state: "working",
    text: `item ${wid}`,
    description: null,
    branch: null,
    worktree: null,
    worker_pane: `%${wid}`,
    agent_working: false,
    agent_asking: false,
    agent_blocked: null,
    step: null,
    waiting: null,
    deklonk: null,
    kind: null,
    merged_prs: [],
    ...over,
  }) as Worker;

const project = (over: Partial<Project> = {}): Project => ({
  id,
  name: "Proj",
  archived: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [],
  files: [],
  cloud_sessions: [],
  account: null,
  account_kind: "claude",
  automatic: false,
  paused: false,
  below_line: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  usage: null,
  queue: 0,
  ...over,
});

type Opts = {
  // Leave out onRenameWorker, as a sidebar that cannot rename does.
  noRename?: boolean;
  cwds?: string[];
  project?: Partial<Project>;
  session?: Session;
  view?: View | null;
  workers?: Worker[];
  openWorker?: number | null;
  unread?: Set<string>;
  worktreePrsOnly?: boolean;
  selected?: boolean;
  waiting?: { questions: number; prs: number; blocked: boolean };
  // Workers and End worker from the queue's own state, as App gives them, with the queue's error line under the row.
  queue?: boolean;
  prHere?: (cwd: string, pr: PullRequest) => boolean;
};

type QueueState = ReturnType<typeof useQueueState>;

// The queue's state for the test's project, as App holds it, and the queue's error line.
function WithQueue({ children }: { children: (q: QueueState) => ReactNode }) {
  const q = useQueueState({ wasOpen: readOpen(), savedBrief: null, dialog: null, settingsOpen: false, pairOpen: false, archivedOpen: false, queueOpen: true, view: null, selectedId: id, contextId: id });
  return (
    <>
      {children(q)}
      <p className="error" role="alert">
        {q.queueError}
      </p>
    </>
  );
}

function panel(o: Opts = {}) {
  const cb = {
    onView: vi.fn(),
    onPrs: vi.fn(),
    onWorker: vi.fn(),
    onEndWorker: vi.fn(),
    onRenameWorker: vi.fn(async (_w: Worker, _name: string) => null as string | null),
    onAddFile: vi.fn(),
    onRemoveFile: vi.fn(async () => null),
    onRemoveProjectContext: vi.fn(async () => null),
    onAddContexts: vi.fn(),
    onSelect: vi.fn(),
  };
  const cwds = o.cwds ?? [folder("r")];
  const rows: Row[] = o.session
    ? [{ key: "s", session: o.session, tmux: null, cwds }]
    : [{ key: "p", project: true, tmux: null, cwds }];
  const view = o.view !== undefined ? o.view : o.session ? { session: "s" } : null;
  const row = (v: View | null, selected: boolean, q?: QueueState) => (
    <ul className="sidebar">
      <ProjectRow
        project={project(o.project)}
        selected={selected}
        rows={rows}
        waiting={o.waiting ?? { questions: 0, prs: 0, blocked: false }}
        unread={o.unread ?? new Set()}
        busy={false}
        onSelect={cb.onSelect}
        onRename={async () => null}
        onArchive={async () => null}
        onDelete={() => {}}
        onAddContexts={cb.onAddContexts}
        onRemoveProjectContext={cb.onRemoveProjectContext}
        onAddFile={cb.onAddFile}
        onRemoveFile={cb.onRemoveFile}
        onConnect={() => {}}
        onSettings={() => {}}
        onMetrics={() => {}}
        worktreePrsOnly={o.worktreePrsOnly ?? false}
        sessionsFetches={0}
        sessionsBusy={false}
        onToggleAutomatic={() => {}}
        productionQuality={false}
        accountTag={null}
        view={v}
        onView={cb.onView}
        onPrs={cb.onPrs}
        prHere={o.prHere ?? (() => true)}
        note={null}
        workers={q ? q.workerRows : o.workers}
        openWorker={o.openWorker}
        onWorker={cb.onWorker}
        onEndWorker={q ? q.endWorker : cb.onEndWorker}
        onRenameWorker={o.noRename ? undefined : q ? q.renameWorker : cb.onRenameWorker}
      />
    </ul>
  );
  const el = (v: View | null, selected = o.selected ?? true) => (o.queue ? <WithQueue>{(q) => row(v, selected, q)}</WithQueue> : row(v, selected));
  const r = render(el(view));
  return { ...cb, ...r, rerender: (v: View | null, selected?: boolean) => r.rerender(el(v, selected)) };
}

// The pull request rows' labels, with the headings between them, in order.
const prList = () =>
  [...document.querySelectorAll(".item.pr .label, .item.pr-branch .label")].map((e) =>
    e.closest(".pr-branch") ? `[${e.textContent}]` : e.textContent,
  );
const prButton = (label: string) => screen.getByText(label).closest("button")!;
const marks = (label: string) => [...prButton(label).querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));
const status = (label: string) => prButton(label).closest("li")!.querySelector(".pr-status-text")?.textContent ?? null;
const heading = (text: string) => screen.getByRole("button", { name: text, expanded: true });
const settle = () => act(async () => {});

test("shows Loading… until the folder's repository answers", async () => {
  backend({ git_repo: () => new Promise(() => {}) });
  panel();
  expect(screen.getByText("Loading…")).toBeTruthy();
  await settle();
  expect(screen.getByText("Loading…")).toBeTruthy();
});

test("a folder's repository error shows in place of the list, with the folder's name when there are several", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => {
      if (cwd === b) throw "not a git repository";
      return { worktrees: [], branches: [] };
    },
  });
  panel({ cwds: [a, b] });
  expect(await screen.findByText("beta not a git repository")).toBeTruthy();
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("lists pull requests that share no file first, with each row's marks", async () => {
  const cwd = folder("r");
  backend({
    pull_requests: () => [
      pr(1, { checks: { state: "failed", failing: ["lint"] }, reviewer: true, files: ["a.ts"] }),
      pr(2, { readyToMerge: true, checks: { state: "passed", failing: [] }, headRefOid: "h2" }),
      pr(3, { mergeable: "CONFLICTING", files: ["a.ts", "b.ts"] }),
      pr(4, { checks: { state: "pending", failing: [] }, mergeStateStatus: "BLOCKED" }),
      pr(5, { state: "MERGED", baseRefName: "b2" }),
      pr(6, { readyToMerge: true, involved: false, files: ["b.ts"] }),
    ],
    commented_pull_requests: () => [1],
    pr_verdicts: () => [
      { folder: cwd, number: 2, head: "h2", yes: true, reason: "small and green" },
      { folder: cwd, number: 1, head: "x", yes: false, reason: "no" },
    ],
  });
  const { onView, onPrs } = panel({ cwds: [cwd] });
  await screen.findByText("#2 b2");
  await waitFor(() => expect(marks("#2 b2")).toContain("Would merge by itself: small and green"));
  expect(prList()).toEqual(["[No shared files]", "#2 b2", "#5 b5", "#4 b4", "[Shared files]", "#1 b1", "#3 b3", "#6 b6"]);
  expect(marks("#2 b2")).toEqual(["Ready to merge", "Checks passed", "Would merge by itself: small and green"]);
  expect(marks("#5 b5")).toEqual(["Merged"]);
  expect(marks("#1 b1")).toEqual(["Checks failed", "You are a reviewer", "You have commented"]);
  expect(marks("#3 b3")).toEqual(["Has conflicts"]);
  expect(marks("#4 b4")).toEqual([]);
  expect(status("#4 b4")).toBe("Running checks");
  expect(prButton("#5 b5").style.getPropertyValue("--depth")).toBe("1");
  expect(prButton("#2 b2").getAttribute("style")).toBeNull();
  expect(prButton("#2 b2").className).toBe("item pr relevant");
  expect(prButton("#2 b2").parentElement!.className).toBe("");
  expect(prButton("#5 b5").parentElement!.className).toBe("stripe");
  expect(prButton("#2 b2").parentElement!.title).toBe("Title 2");
  expect(screen.getByText("No shared files", { selector: ".pr-branch .label" }).closest("li")!.title).toBe("No shared files");
  // #6 is the sixth row and is listed with no button to reveal it.
  expect(screen.getByText("#6 b6")).toBeTruthy();
  expect(screen.queryByText(/more…/)).toBeNull();
  expect(onPrs).toHaveBeenCalledWith(cwd, expect.arrayContaining([expect.objectContaining({ number: 6 })]));
  fireEvent.click(prButton("#2 b2"));
  expect(onView).toHaveBeenCalledWith({ session: "p", pr: 2, cwd });
  expect(prCache.get(cwd)!.map((p) => p.number)).toEqual([1, 2, 3, 4, 5, 6]);
  expect(JSON.parse(localStorage.getItem("pullRequests")!)[cwd]).toHaveLength(6);
});

test("the open pull request is marked current; with no checks there are no blank marks", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2)] });
  panel({ cwds: [cwd], view: { session: "p", pr: 2, cwd } });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2"]);
  expect(prButton("#2 b2").getAttribute("aria-current")).toBe("true");
  expect(prButton("#1 b1").getAttribute("aria-current")).toBeNull();
  expect(prButton("#1 b1").querySelector(".mark")).toBeNull();
  expect(screen.queryByText(/more…|Show all|Show fewer/)).toBeNull();
});

test("a row with no checks gets a blank mark when another row has one", async () => {
  backend({ pull_requests: () => [pr(1), pr(2, { checks: { state: "passed", failing: [] } })] });
  panel();
  await screen.findByText("#1 b1");
  expect(prButton("#1 b1").querySelector("span.mark")).toBeTruthy();
});

test("a blocked agent's dot and the project's count pulse; an agent that only asks keeps a steady dot", async () => {
  backend({ pull_requests: () => [] });
  panel({
    waiting: { questions: 2, prs: 0, blocked: true },
    workers: [worker(1, { agent_asking: true, agent_blocked: "Waiting for your answer" }), worker(2, { agent_blocked: "Stopped at its usage limit" }), worker(3)],
  });
  await settle();
  expect(document.querySelector(".waiting")!.className).toBe("waiting blocked");
  expect(screen.getByRole("img", { name: "Waiting for your answer" }).className).toBe("dot blocked");
  expect(screen.getByRole("img", { name: "Stopped at its usage limit" }).className).toBe("dot blocked");
  expect(document.querySelectorAll(".agent-row .dot")).toHaveLength(2);
});

test("an agent's robot keeps its number, and its tooltip adds the agent's name once it has one", async () => {
  backend({ pull_requests: () => [] });
  panel({ workers: [worker(1, { agent_number: 1, agent_name: "plucky-otter" }), worker(2, { agent_number: 2 })] });
  await settle();
  const named = screen.getByRole("img", { name: "Agent 1, plucky-otter" });
  expect(named.getAttribute("title")).toBe("Agent 1, plucky-otter");
  expect(named.querySelector(".agent-number")!.textContent).toBe("1");
  expect(screen.getByRole("img", { name: "Agent 2" }).getAttribute("title")).toBe("Agent 2");
});

test("a count of pull requests alone stays steady red", async () => {
  backend({ pull_requests: () => [] });
  panel({ waiting: { questions: 0, prs: 1, blocked: false } });
  await settle();
  expect(document.querySelector(".waiting")!.className).toBe("waiting");
});

test("agents on a pull request's branch show their step under the row, an idle agent shows a waiting mark, and a wait for a working tree shows none", async () => {
  backend({
    pull_requests: () => [
      pr(1, { checks: { state: "passed", failing: [] } }),
      pr(2),
      pr(3),
      pr(4, { checks: { state: "pending", failing: [] } }),
      pr(5),
    ],
  });
  panel({
    workers: [
      worker(1, { branch: "b1", agent_working: true, step: "Running tests" }),
      worker(2, { branch: "b2", agent_working: true, text: "fix the thing" }),
      worker(3, { branch: "b3", agent_working: false, state: "checks" }),
      worker(4, { branch: "b4", agent_working: true }),
      worker(5, { branch: "b5", agent_working: true }),
      worker(6, { branch: "b5", agent_working: false }),
      worker(7, { branch: "b5", worker_pane: null, deklonk: 42, waiting: "all 4 are in use" }),
    ],
  });
  await screen.findByText("#1 b1");
  expect(marks("#1 b1")).toEqual(["Checks passed"]);
  expect(status("#1 b1")).toBe("Running tests");
  expect(status("#2 b2")).toBe("Working…");
  expect(marks("#3 b3")).toEqual(["Waiting"]);
  expect(status("#3 b3")).toBeNull();
  expect(marks("#4 b4")).toEqual([]);
  expect(status("#4 b4")).toBe("Working…");
  expect(marks("#5 b5")).toEqual(["Waiting for its deklonk ticket #42"]);
  expect(status("#5 b5")).toBe("Working…");
});

test("the status line under a pull request with a working agent shows its number and opens its pane", async () => {
  backend({ pull_requests: () => [pr(1), pr(2, { checks: { state: "pending", failing: [] } })] });
  const { onWorker, onView } = panel({
    workers: [
      worker(7, { branch: "b1", agent_working: true, step: "Running tests", agent_number: 3, agent_name: "odd-yak" }),
      worker(8, { branch: "b1", agent_working: true, agent_number: 4 }),
    ],
  });
  await screen.findByText("#1 b1");
  const line = prButton("#1 b1").closest("li")!.querySelector(".pr-status")!;
  expect(line.tagName).toBe("BUTTON");
  expect(line.querySelector(".pr-status-text")!.textContent).toBe("Agents are working on this");
  expect(line.querySelector("[aria-label='Agent 3, odd-yak']")!.getAttribute("title")).toBe("Agent 3, odd-yak");
  expect(line.querySelector("[aria-label='Agent 4']")).toBeNull();
  fireEvent.click(line);
  expect(onWorker).toHaveBeenCalledWith(7);
  expect(onView).not.toHaveBeenCalled();
  const checks = prButton("#2 b2").closest("li")!.querySelector(".pr-status")!;
  expect(checks.tagName).toBe("DIV");
  expect(checks.querySelector("[aria-label]")).toBeNull();
});

test("the grouping is chosen on the heading, saved per project, and read back", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    pull_requests: ({ cwd }) =>
      cwd === a
        ? [pr(1, { headRefName: "shared", files: ["x.ts"] }), pr(2, { files: ["x.ts"] })]
        : [pr(3, { headRefName: "shared", files: ["x.ts"] }), pr(4, { files: ["y.ts"] })],
  });
  const first = panel({ cwds: [a, b] });
  await screen.findByText("#3 shared");
  await screen.findByText("#1 shared");
  const select = () => screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement;
  const choose = (value: string) => fireEvent.change(select(), { target: { value } });
  expect(Array.from(select().options).map((o) => o.textContent)).toEqual(["Conflicts", "Repo", "Branch name"]);
  expect(select().value).toBe("files");
  // The same path in two repos is not shared.
  expect(prList()).toEqual(["[alpha]", "[Shared files]", "#1 shared", "#2 b2", "[beta]", "[No shared files]", "#3 shared", "#4 b4"]);
  expect(screen.getAllByText("Shared files")[0].closest("li")!.className).toBe("item pr-branch pr-group");
  expect(screen.getByText("alpha", { selector: ".pr-branch .label" }).closest("li")!.className).toBe("item pr-branch pr-repo");
  choose("repo");
  expect(select().value).toBe("repo");
  expect(prList()).toEqual(["[alpha]", "#1 shared", "#2 b2", "[beta]", "#3 shared", "#4 b4"]);
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("repo");
  choose("branch");
  expect(prList()).toEqual(["[shared]", "alpha #1 shared", "beta #3 shared", "[Not grouped]", "alpha #2 b2", "beta #4 b4"]);
  // Choosing from the dropdown does not fold the group.
  expect(heading("Pull requests")).toBeTruthy();
  first.unmount();
  panel({ cwds: [a, b] });
  await screen.findByText("alpha #1 shared");
  expect(select().value).toBe("branch");
});

test.each(["mergeable", "bogus"])("a saved grouping of %s opens in Conflicts", async (saved) => {
  localStorage.setItem(`${id}/prGrouping`, saved);
  backend({ pull_requests: () => [pr(1)] });
  panel();
  await screen.findByText("#1 b1");
  expect((screen.getByRole("combobox", { name: "Group pull requests by" }) as HTMLSelectElement).value).toBe("files");
  expect(localStorage.getItem(`${id}/prGrouping`)).toBe("files");
});

test("a pull request hidden by only mine makes no file shared", async () => {
  backend({
    pull_requests: () => [pr(1, { files: ["x.ts"] }), pr(2, { involved: false, files: ["x.ts"] }), pr(3, { files: ["y.ts"] })],
  });
  panel({ worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#3 b3"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[No shared files]", "#3 b3", "[Shared files]", "#1 b1", "#2 b2"]);
});

test("a pull request error shows once when every folder gives it, else with its folder's name", async () => {
  const [a, b, c] = [folder("alpha"), folder("beta"), folder("gamma")];
  backend({
    pull_requests: ({ cwd }) => {
      throw cwd === c ? "gh failed" : "rate limit";
    },
  });
  panel({ cwds: [a, b, c] });
  expect(await screen.findByText("rate limit")).toBeTruthy();
  expect(screen.getByText("gamma gh failed")).toBeTruthy();
  expect(screen.queryByText("alpha rate limit")).toBeNull();
  expect(screen.getAllByText(/rate limit/)).toHaveLength(1);
});

test("an error clears once the folder answers", async () => {
  let fail = true;
  backend({
    pull_requests: () => {
      if (fail) throw "offline";
      return [pr(1)];
    },
  });
  vi.useFakeTimers({ shouldAdvanceTime: true });
  try {
    panel();
    expect(await screen.findByText("offline")).toBeTruthy();
    fail = false;
    await act(async () => {
      await vi.advanceTimersByTimeAsync(5000);
    });
    await screen.findByText("#1 b1");
    expect(screen.queryByText("offline")).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("every involved pull request is listed with no more… button; Show all adds the others and Show fewer hides them", async () => {
  backend({
    pull_requests: () => [1, 2, 3, 4, 5, 6, 7, 8, 9].map((i) => pr(i, { involved: i <= 7, checks: { state: "passed", failing: [] } })),
  });
  panel({ worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  expect(prList()).toHaveLength(8);
  expect(screen.queryByText(/more…/)).toBeNull();
  expect(screen.queryByText("#8 b8")).toBeNull();
  const all = screen.getByText("Show all").closest("button")!;
  expect(all.getAttribute("aria-expanded")).toBe("false");
  expect(all.querySelector("span.mark")).toBeTruthy();
  fireEvent.click(all);
  expect(prList()).toHaveLength(10);
  expect(screen.getByText("#9 b9")).toBeTruthy();
  const fewer = screen.getByText("Show fewer").closest("button")!;
  expect(fewer.getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(fewer);
  expect(prList()).toHaveLength(8);
  expect(screen.queryByText("#8 b8")).toBeNull();
});

test("with the involved-only option off, all pull requests list with no button", async () => {
  backend({ pull_requests: () => [1, 2, 3, 4, 5, 6, 7].map((i) => pr(i, { involved: false })) });
  panel();
  await screen.findByText("#1 b1");
  expect(screen.getByText("#7 b7")).toBeTruthy();
  expect(screen.queryByText(/more…|Show all|Show fewer/)).toBeNull();
});

test("with only my pull requests on, the others come after Show all", async () => {
  const cwd = folder("r");
  const wt = folder("wt");
  backend({
    git_repo: () => ({ worktrees: [{ path: wt, branch: "b5" }], branches: [] }),
    pull_requests: () => [
      pr(1),
      pr(2, { involved: false }),
      pr(3, { involved: false, dependabot: true }),
      pr(4, { involved: false }),
      pr(5, { involved: false }),
      pr(6, { involved: false }),
    ],
    commented_pull_requests: () => [4],
  });
  panel({ cwds: [cwd], worktreePrsOnly: true, view: { session: "p", pr: 6, cwd } });
  await screen.findByText("#4 b4");
  // #3 is Dependabot's, which counts only with the project's switch on; #6 is the open one.
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#6 b6"]);
  expect(prButton("#6 b6").className).toBe("item pr");
  expect(prButton("#4 b4").className).toBe("item pr relevant");
  const all = screen.getByText("Show all").closest("button")!;
  expect(all.querySelector("span.mark")).toBeNull();
  fireEvent.click(all);
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#6 b6", "#2 b2", "#3 b3"]);
  expect(screen.queryByText("Show all")).toBeNull();
  fireEvent.click(screen.getByText("Show fewer"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#6 b6"]);
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("opening a pull request that Show fewer would hide keeps the Show fewer button", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2, { involved: false })] });
  const r = panel({ cwds: [cwd], worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  fireEvent.click(screen.getByText("Show all"));
  r.rerender({ session: "p", pr: 2, cwd });
  expect(screen.getByText("Show fewer")).toBeTruthy();
  fireEvent.click(screen.getByText("Show fewer"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2"]);
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("a pull request another project's queue item is on is left out, unless it is the open one", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2), pr(3)] });
  const r = panel({ cwds: [cwd], prHere: (c, p) => c === cwd && p.number === 1 });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1"]);
  r.rerender({ session: "p", pr: 2, cwd });
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2"]);
});

test("Dependabot's pull requests count as mine with the project's switch on", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1, { involved: false, dependabot: true }), pr(2, { involved: false })] });
  panel({ cwds: [cwd], worktreePrsOnly: true, project: { dependabot_overrides: { [cwd]: true } } });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1"]);
});

test("Show all stays until the panel closes", async () => {
  backend({ pull_requests: () => [1, 2, 3, 4, 5, 6, 7].map((i) => pr(i, { involved: i < 7 })) });
  const r = panel({ worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  fireEvent.click(screen.getByText("Show all"));
  expect(screen.getByText("#7 b7")).toBeTruthy();
  // Folding the project closes the panel, which folds the list back.
  fireEvent.click(r.container.querySelector("button.name")!);
  fireEvent.click(r.container.querySelector("button.name")!);
  await settle();
  expect(screen.queryByText("#7 b7")).toBeNull();
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("a closed panel fetches nothing", async () => {
  panel({ selected: false });
  await settle();
  expect(calls("pull_requests")).toEqual([]);
  expect(calls("git_repo")).toEqual([]);
});

test("a pull request gone from the list is cleaned up after, and its note shows until dismissed", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  prCache.set(a, [
    pr(1),
    pr(2, { state: "MERGED" }),
    pr(3),
    pr(4, { involved: false }),
    pr(5),
    pr(6),
    pr(7),
  ]);
  const conflict = { number: 9, title: "Nine", headRefName: "b9", baseRefName: "main" };
  backend({
    pull_requests: ({ cwd }) => (cwd === a ? [pr(3), pr(7, { state: "MERGED" })] : []),
    clean_up_merged: ({ number }) => {
      if (number === 1) return { note: "could not delete branch b1", conflicts: [conflict] };
      if (number === 5) return null;
      if (number === 7) return { note: "", conflicts: [] };
      throw "clean-up failed";
    },
  });
  panel({ cwds: [a, b] });
  expect(await screen.findByText("alpha #1: could not delete branch b1")).toBeTruthy();
  expect(await screen.findByText("alpha clean-up failed")).toBeTruthy();
  expect(calls("clean_up_merged")).toEqual([
    { cwd: a, number: 1 },
    { cwd: a, number: 5 },
    { cwd: a, number: 6 },
    { cwd: a, number: 7 },
  ]);
  expect(calls("add_finishing_item")).toEqual([{ cwd: a, kind: "conflict", number: 9, title: "Nine", branch: "b9", note: "" }]);
  fireEvent.click(screen.getByRole("button", { name: "Dismiss" }));
  expect(screen.queryByText("alpha #1: could not delete branch b1")).toBeNull();
});

test("several merge notes dismiss one at a time", async () => {
  const cwd = folder("r");
  prCache.set(cwd, [pr(1), pr(2)]);
  backend({ clean_up_merged: ({ number }) => ({ note: `note ${number}`, conflicts: [] }) });
  panel({ cwds: [cwd] });
  await screen.findByText("#2: note 2");
  fireEvent.click(screen.getAllByRole("button", { name: "Dismiss" })[1]);
  expect(screen.getByText("#1: note 1")).toBeTruthy();
  expect(screen.queryByText("#2: note 2")).toBeNull();
});

test("my pull requests with failed checks or a conflict add one item each per head commit", async () => {
  const cwd = folder("r");
  localStorage.setItem("checksTold", "{}");
  backend({
    pull_requests: () => [
      pr(1, { mine: true, headRefOid: "h1", checks: { state: "failed", failing: ["lint", "test"] } }),
      pr(2, { mine: true, headRefOid: "h2", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["build"] } }),
      pr(3, { mine: false, headRefOid: "h3", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(4, { mine: true, mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(5, { mine: true, headRefOid: "h5", state: "MERGED", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["x"] } }),
      pr(6, { mine: true, headRefOid: "h6", checks: { state: "passed", failing: [] } }),
    ],
  });
  const first = panel({ cwds: [cwd] });
  await screen.findByText("#1 b1");
  const items = [
    { cwd, kind: "checks", number: 1, title: "Title 1", branch: "b1", note: "lint, test" },
    { cwd, kind: "conflict", number: 2, title: "Title 2", branch: "b2", note: "" },
    { cwd, kind: "checks", number: 2, title: "Title 2", branch: "b2", note: "build" },
  ];
  expect(calls("add_finishing_item")).toEqual(items);
  expect(JSON.parse(localStorage.getItem("checksTold")!)).toMatchObject({ [`${cwd}\n1`]: "h1", [`${cwd}\n2`]: "h2" });
  expect(JSON.parse(localStorage.getItem("conflictsTold")!)).toMatchObject({ [`${cwd}\n2`]: "h2" });
  first.unmount();
  // The same head commits again: nothing new. A pull request gone from the list leaves the record.
  backend({ pull_requests: () => [pr(2, { mine: true, headRefOid: "h2", mergeable: "CONFLICTING", checks: { state: "failed", failing: ["build"] } })] });
  panel({ cwds: [cwd] });
  await screen.findByText("#2 b2");
  await settle();
  expect(calls("add_finishing_item")).toEqual(items);
  const told = JSON.parse(localStorage.getItem("checksTold")!);
  expect(told[`${cwd}\n2`]).toBe("h2");
  expect(`${cwd}\n1` in told).toBe(false);
});

test("a failing add_finishing_item shows in the queue's error line, and a failing localStorage is ignored", async () => {
  const cwd = folder("r");
  const setItem = Storage.prototype.setItem;
  vi.spyOn(Storage.prototype, "setItem").mockImplementation(function (this: Storage, k: string, v: string) {
    if (k === "checksTold" || k === "pullRequests") throw new Error("quota");
    setItem.call(this, k, v);
  });
  backend({
    pull_requests: () => [pr(1, { mine: true, headRefOid: "h1", checks: { state: "failed", failing: ["lint"] } })],
    add_finishing_item: () => {
      throw "no queue";
    },
  });
  try {
    panel({ cwds: [cwd], queue: true });
    await screen.findByText("#1 b1");
    await settle();
    expect(screen.getByRole("alert").textContent).toBe("The failed checks on #1 could not be queued for fixing: no queue");
    expect(calls("add_finishing_item")).toHaveLength(1);
  } finally {
    vi.mocked(Storage.prototype.setItem).mockRestore();
  }
});

test("cached pull requests show at once, before the folder answers", async () => {
  const cwd = folder("r");
  prCache.set(cwd, [pr(8)]);
  backend({ pull_requests: () => new Promise(() => {}) });
  panel({ cwds: [cwd] });
  expect(await screen.findByText("#8 b8")).toBeTruthy();
});

test("Agents lists running workers with their state, marks and end buttons", async () => {
  const { onWorker, onEndWorker } = panel({
    workers: [
      worker(1, { agent_working: true, step: "Editing files" }),
      worker(2, { state: "talking" }),
      worker(3, { state: "checks" }),
      worker(4, { agent_asking: true, waiting: "all 4 are in use" }),
      worker(5),
      worker(6, { worker_pane: null }),
    ],
    openWorker: 3,
    unread: new Set(["w\n5"]),
  });
  await settle();
  const line = (label: string) => screen.getByText(label).closest("button")!;
  const lineMarks = (label: string) => [...line(label).querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));
  expect(screen.queryByText("Worker 6")).toBeNull();
  expect(lineMarks("Worker 1")).toEqual(["Worker", "Working"]);
  expect(screen.getByText("Editing files")).toBeTruthy();
  expect(lineMarks("Worker 2")).toEqual(["Chat", "Waiting for your reply"]);
  expect(lineMarks("Worker 3")).toEqual(["Worker", "Waiting for checks"]);
  expect(lineMarks("Worker 4")).toEqual(["Waiting for you", "Worker", "Waiting for your reply"]);
  expect(lineMarks("Worker 5")).toEqual(["Unread", "Worker", "Waiting"]);
  expect(line("Worker 3").getAttribute("aria-current")).toBe("true");
  expect(line("Worker 1").getAttribute("aria-current")).toBeNull();
  fireEvent.click(line("Worker 5"));
  expect(onWorker).toHaveBeenCalledWith(5);
  const end2 = screen.getByRole("button", { name: "End the conversation Worker 2" });
  expect(end2.title).toBe("End this conversation");
  const end1 = screen.getByRole("button", { name: "End the worker on Worker 1" });
  expect(end1.title).toBe("End this worker; its item goes to Stopped");
  fireEvent.click(end1);
  fireEvent.click(end2);
  expect(onEndWorker.mock.calls.map(([w]) => w.id)).toEqual([1, 2]);
});

test("an agent row shows a button for each preview it left running, which opens it without selecting the row", async () => {
  const { onWorker } = panel({
    workers: [worker(1, { state: "talking", agent_previews: ["http://127.0.0.1:8767", "http://localhost:5173/"] }), worker(2)],
  });
  await settle();
  const previews = [...document.querySelectorAll<HTMLButtonElement>(".agent-row .preview")];
  expect(previews.map((b) => [b.getAttribute("aria-label"), b.title])).toEqual([
    ["Open http://127.0.0.1:8767", "Left running for you to look at: http://127.0.0.1:8767"],
    ["Open http://localhost:5173/", "Left running for you to look at: http://localhost:5173/"],
  ]);
  expect(previews.every((b) => b.closest("li")!.textContent!.includes("Worker 1"))).toBe(true);
  fireEvent.click(previews[0]);
  expect(calls("open_url")).toEqual([{ url: "http://127.0.0.1:8767" }]);
  expect(onWorker).not.toHaveBeenCalled();
});

// A running item of the test's project in every project's queue.
const queued = (wid: number, over: Partial<QueueItem> = {}) => makeItem({ id: wid, project_id: id, state: "working", description: `item ${wid}`, worker_pane: `%${wid}`, ...over });
const endButton = (label: string) => screen.queryByRole("button", { name: `End the worker on ${label}` });

test("End worker takes the worker off Agents at once, while end_agent runs", async () => {
  backend({ list_all_queue: () => [queued(1), queued(2)], end_agent: () => new Promise(() => {}) });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  expect(endButton("item 1")).toBeNull();
  expect(screen.queryByText("item 1")).toBeNull();
  expect(endButton("item 2")).toBeTruthy();
  expect(calls("end_agent")).toEqual([{ pane: "%1" }]);
});

test("End worker that fails puts the worker back and shows why in the queue's error line", async () => {
  let ending!: { reject: (e: unknown) => void };
  backend({ list_all_queue: () => [queued(1)], end_agent: () => new Promise((_, reject) => (ending = { reject })) });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  expect(endButton("item 1")).toBeNull();
  await act(async () => ending.reject("That pane is not an agent's."));
  expect(endButton("item 1")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("That pane is not an agent's.");
});

test("End worker that succeeds keeps the worker off Agents until a later load shows it gone", async () => {
  let load: Promise<QueueItem[]> | QueueItem[] = [queued(1, { state: "checks" })];
  let landed!: (items: QueueItem[]) => void;
  backend({
    list_all_queue: () => load,
    end_agent: () => void (load = new Promise((resolve) => (landed = resolve))),
  });
  panel({ queue: true });
  fireEvent.click(await screen.findByRole("button", { name: "End the worker on item 1" }));
  await settle();
  // The load after the command is still out: the worker stays off.
  expect(calls("end_agent")).toHaveLength(1);
  expect(screen.queryByText("item 1")).toBeNull();
  await act(async () => landed([queued(1, { state: "checks", worker_pane: null })]));
  expect(screen.queryByText("item 1")).toBeNull();
  expect(screen.getByRole("alert").textContent).toBe("");
});

const rowButton = (label: string) => screen.getByText(label).closest("button")!;
const renameByDoubleClick = (label: string) => fireEvent.doubleClick(rowButton(label));
const nameField = () => screen.getByRole<HTMLInputElement>("textbox", { name: "Conversation name" });

test("Double-clicking a conversation's row opens its name field, and a worker's row does not", async () => {
  panel({ workers: [worker(1, { state: "talking" }), worker(2)] });
  await settle();
  expect(screen.queryByRole("button", { name: /^Rename the conversation/ })).toBeNull();
  renameByDoubleClick("Worker 2");
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
  renameByDoubleClick("Worker 1");
  expect(nameField().value).toBe("Worker 1");
});

test("Double-clicking a conversation's row does nothing without a way to rename", async () => {
  panel({ workers: [worker(1, { state: "talking" })], noRename: true });
  await settle();
  renameByDoubleClick("Worker 1");
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
});

test("Rename names a conversation in place, its row shows the new name, and focus goes back to the row", async () => {
  let title = "item 1";
  backend({
    list_all_queue: () => [queued(1, { state: "talking", description: title })],
    rename_queue_item: ({ name }: { name: string }) => void (title = name),
  });
  panel({ queue: true });
  await screen.findByText("item 1");
  renameByDoubleClick("item 1");
  expect(nameField().value).toBe("item 1");
  expect(document.activeElement).toBe(nameField());
  fireEvent.change(nameField(), { target: { value: "  Daily check " } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(calls("rename_queue_item")).toEqual([{ id: 1, name: "Daily check" }]);
  expect(screen.queryByRole("textbox", { name: "Conversation name" })).toBeNull();
  expect(screen.getByText("Daily check")).toBeTruthy();
  expect(document.activeElement).toBe(rowButton("Daily check"));
});

test("Rename that fails keeps the field open with the error and the old name on the row", async () => {
  backend({
    list_all_queue: () => [queued(1, { state: "talking" })],
    rename_queue_item: () => Promise.reject("This item is no longer in the queue."),
  });
  panel({ queue: true });
  await screen.findByText("item 1");
  renameByDoubleClick("item 1");
  fireEvent.change(nameField(), { target: { value: "Daily check" } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await settle();
  expect(nameField().value).toBe("Daily check");
  expect(screen.getByText("This item is no longer in the queue.")).toBeTruthy();
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(screen.getByText("item 1")).toBeTruthy();
  expect(screen.getByRole("alert").textContent).toBe("");
});

test("Escape in the conversation's name field closes it without renaming", async () => {
  const { onRenameWorker } = panel({ workers: [worker(1, { state: "talking" })] });
  await settle();
  renameByDoubleClick("Worker 1");
  fireEvent.change(nameField(), { target: { value: "Other" } });
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(onRenameWorker).not.toHaveBeenCalled();
  expect(screen.getByText("Worker 1")).toBeTruthy();
});

test("collapsed groups give their counts and dots", async () => {
  const cwd = folder("r");
  backend({
    git_repo: () => ({ worktrees: [{ path: `${cwd}`, branch: "main" }], branches: [{ name: "main" }, { name: "b1" }, { name: "loose" }] }),
    pull_requests: () => [pr(1, { readyToMerge: true }), pr(2)],
    markdown_files: () => [{ label: "README.md", path: `${cwd}/README.md` }],
  });
  panel({
    cwds: [cwd],
    workers: [worker(1), worker(2, { agent_asking: true })],
    project: { project_contexts: [{ path: "/ctx", tmux_session: null }], files: ["/elsewhere/x.md"] },
  });
  await screen.findByText("#1 b1");
  await screen.findByText("README.md");
  for (const g of ["Pull requests", "Agents", "Project context", "Important files", "Artifacts", "Branches", "Working trees"]) {
    fireEvent.click(heading(g));
  }
  const shut = async (name: RegExp) => (await screen.findByRole("button", { name, expanded: false })).getAttribute("aria-label");
  expect(await shut(/^Pull requests/)).toBe("Pull requests, 2 hidden, something here is waiting for you");
  expect(await shut(/^Agents/)).toBe("Agents, 2 hidden, something here is waiting for you");
  expect(await shut(/^Project context/)).toBe("Project context, 1 hidden");
  expect(await shut(/^Important files/)).toBe("Important files, 2 hidden");
  expect(await shut(/^Artifacts/)).toBe("Artifacts");
  expect(await shut(/^Branches/)).toBe("Branches, 2 hidden");
  expect(await shut(/^Working trees/)).toBe("Working trees, 1 hidden");
});

test("collapsed Agents shows an unread worker's blue dot, and nothing when there is none", async () => {
  const first = panel({ workers: [worker(1), worker(2)], unread: new Set(["w\n2"]) });
  await settle();
  fireEvent.click(heading("Agents"));
  expect((await screen.findByRole("button", { name: /^Agents/, expanded: false })).getAttribute("aria-label")).toBe(
    "Agents, 2 hidden, something here changed",
  );
  first.unmount();
  panel({ workers: [worker(1)] });
  await settle();
  expect((await screen.findByRole("button", { name: /^Agents/, expanded: false })).getAttribute("aria-label")).toBe("Agents, 1 hidden");
});

test("counts wait for every folder to answer", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => (cwd === a ? { worktrees: [], branches: [{ name: "x" }] } : new Promise(() => {})),
    markdown_files: ({ cwd }) => (cwd === a ? [] : new Promise(() => {})),
  });
  panel({ cwds: [a, b] });
  await settle();
  for (const g of ["Important files", "Branches", "Working trees"]) fireEvent.click(heading(g));
  expect((await screen.findByRole("button", { name: /^Branches/, expanded: false })).getAttribute("aria-label")).toBe("Branches");
  expect(screen.getByRole("button", { name: /^Working trees/, expanded: false }).getAttribute("aria-label")).toBe("Working trees");
  expect(screen.getByRole("button", { name: /^Important files/, expanded: false }).getAttribute("aria-label")).toBe("Important files");
});

test("Branches lists those without a pull request, with the folder's name when there are several", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => ({ worktrees: [], branches: cwd === a ? [{ name: "b1" }, { name: "loose" }] : [{ name: "b1" }] }),
    pull_requests: ({ cwd }) => (cwd === a ? [pr(1)] : []),
  });
  panel({ cwds: [a, b] });
  await screen.findByText("#1 b1");
  const rows = [...document.querySelectorAll("li.item.branch")];
  expect(rows.map((r) => [r.textContent, r.getAttribute("title")])).toEqual([
    ["alpha loose", "loose"],
    ["beta b1", "b1"],
  ]);
});

test("a branch shows the files it changed, in folders, and a file opens its diff", async () => {
  const cwd = folder("r");
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "feat" }, { name: "other" }] }),
    branch_changes: () => ({
      base: "main",
      files: [
        { path: "src/z.ts", from: "src/z.ts", status: "" },
        { path: "new.md", from: "old.md", status: "renamed" },
        { path: "src/a.ts", from: "src/a.ts", status: "added" },
      ],
    }),
  });
  const r = panel({ cwds: [cwd] });
  const show = await screen.findByRole("button", { name: "Show the files changed on feat" });
  expect(show.getAttribute("aria-expanded")).toBe("false");
  expect(show.title).toBe("Show the files changed on feat");
  fireEvent.click(show);
  expect(await screen.findByText("Loading…")).toBeTruthy();
  await screen.findByText("new.md");
  expect(calls("branch_changes")).toEqual([{ cwd, branch: "feat" }]);
  expect(screen.getByRole("button", { name: "Hide the files changed on feat" }).getAttribute("aria-expanded")).toBe("true");
  const tree = document.querySelector(".file-tree")!;
  expect([...tree.querySelectorAll("li")].map((li) => li.title)).toEqual(["src", "src/a.ts (added)", "src/z.ts", "new.md (renamed)"]);
  fireEvent.click(screen.getByText("src"));
  expect(screen.queryByText("a.ts")).toBeNull();
  fireEvent.click(screen.getByText("src"));
  fireEvent.click(screen.getByText("new.md"));
  expect(r.onView).toHaveBeenCalledWith({ session: "p", cwd, branch: "feat", file: "new.md", from: "old.md", label: "new.md on feat" });
  fireEvent.click(screen.getByText("a.ts"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", cwd, branch: "feat", file: "src/a.ts", from: undefined, label: "a.ts on feat" });
  const current = () => screen.getByText("a.ts").closest("button")!.getAttribute("aria-current");
  r.rerender({ session: "p", cwd, branch: "feat", file: "src/a.ts" });
  expect(current()).toBe("true");
  r.rerender({ session: "p", cwd, branch: "other", file: "src/a.ts" });
  expect(current()).toBeNull();
  r.rerender({ session: "p", cwd: folder("elsewhere"), branch: "feat", file: "src/a.ts" });
  expect(current()).toBeNull();
  r.rerender({ session: "q", cwd, branch: "feat", file: "src/a.ts" });
  expect(current()).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on feat" }));
  expect(screen.queryByText("new.md")).toBeNull();
});

test("a branch's files say when it changes none, or why they could not be read", async () => {
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "same" }, { name: "broken" }] }),
    branch_changes: ({ branch }) => {
      if (branch === "broken") throw "This repository has no base branch to compare with.";
      return { base: "main", files: [] };
    },
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files changed on same" }));
  expect(await screen.findByText("This branch changes no files.")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Show the files changed on broken" }));
  expect(await screen.findByText("This repository has no base branch to compare with.")).toBeTruthy();
});

test("a branch hidden before its files arrive drops the late answer", async () => {
  let answer!: (v: unknown) => void;
  let fail!: (e: unknown) => void;
  backend({
    git_repo: () => ({ worktrees: [], branches: [{ name: "a" }, { name: "b" }] }),
    branch_changes: ({ branch }) => new Promise((res, rej) => (branch === "a" ? (answer = res) : (fail = rej))),
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files changed on a" }));
  fireEvent.click(screen.getByRole("button", { name: "Show the files changed on b" }));
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on a" }));
  fireEvent.click(screen.getByRole("button", { name: "Hide the files changed on b" }));
  await act(async () => {
    answer({ base: "main", files: [{ path: "x.ts", from: "x.ts", status: "" }] });
    fail("gone");
  });
  expect(screen.queryByText("x.ts")).toBeNull();
  expect(screen.queryByText("gone")).toBeNull();
});

test("Working trees lists linked trees and held slots, each opening its file tree", async () => {
  const cwd = folder("r");
  const slot = folder("wt-1");
  const free = folder("wt-2");
  const other = folder("feature");
  backend({
    git_repo: () => ({
      worktrees: [
        { path: slot, branch: null },
        { path: free, branch: "x" },
        { path: other, branch: "f" },
        { path: folder("wtc-1"), branch: "y" },
        { path: folder("wt-3-catty-shad"), branch: null },
        { path: folder("agent-4-dopey-lion"), branch: null },
        { path: folder("wtc-5-mardy-mink"), branch: "chat-branch" },
        { path: "/Users/u/harness-harness/triage/Users-u-r", branch: null },
      ],
      branches: [],
    }),
    browse_files: ({ dir }) => [{ name: "a.md", path: `${dir}/a.md`, dir: false }],
  });
  const workers = [worker(1, { worktree: slot, branch: "item-branch" }), worker(2, { worktree: folder("wtc-5-mardy-mink"), state: "talking" })];
  const r = panel({ cwds: [cwd], workers });
  const slotRow = (await screen.findByText("wt-1 item-branch")).closest("li")!;
  expect(slotRow.className).toBe("item tree");
  expect(slotRow.title).toBe(slot);
  expect(slotRow.style.viewTransitionName).toBe(`tree-${slot.replace(/[^\w-]/g, "_")}`);
  expect(screen.queryByText(/wt-2/)).toBeNull();
  expect(document.querySelector(".nested-trees")).toBeNull();
  expect(screen.queryByText(/wtc-1|wt-3|agent-4|triage/)).toBeNull();
  expect(screen.getByText("wtc-5-mardy-mink chat-branch")).toBeTruthy();
  const show = screen.getByRole("button", { name: "Show the files in feature" });
  expect(show.getAttribute("aria-expanded")).toBe("false");
  expect(show.title).toBe("Show the files in feature");
  fireEvent.click(show);
  const file = await screen.findByText("a.md");
  expect(screen.getByRole("button", { name: "Hide the files in feature" }).getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(file);
  expect(r.onView).toHaveBeenCalledWith({ session: "p", file: `${other}/a.md`, label: "a.md", tree: true });
  r.rerender({ session: "p", file: `${other}/a.md`, tree: true });
  expect(screen.getByText("a.md").closest("button")!.getAttribute("aria-current")).toBe("true");
  r.rerender({ session: "p", file: `${other}/a.md` });
  expect(screen.getByText("a.md").closest("button")!.getAttribute("aria-current")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: "Hide the files in feature" }));
  expect(screen.queryByText("a.md")).toBeNull();
});

test("a working tree's file tree opens folders in place, and says when a folder is empty or unreadable", async () => {
  const tree = folder("feature");
  backend({
    git_repo: () => ({ worktrees: [{ path: tree, branch: "f" }], branches: [] }),
    browse_files: ({ dir }) => {
      if (dir === tree) return [{ name: "docs", path: `${dir}/docs`, dir: true }, { name: "locked", path: `${dir}/locked`, dir: true }];
      if (dir.endsWith("locked")) throw "Permission denied";
      return [];
    },
  });
  panel();
  fireEvent.click(await screen.findByRole("button", { name: "Show the files in feature" }));
  const docs = (await screen.findByText("docs")).closest("button")!;
  expect(docs.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(docs);
  expect(docs.getAttribute("aria-expanded")).toBe("true");
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
  fireEvent.click(screen.getByText("locked"));
  expect(await screen.findByText("Permission denied")).toBeTruthy();
  fireEvent.click(docs);
  expect(screen.queryByText("Nothing to show in this folder.")).toBeNull();
});

test("with several folders, working trees sit under their folder's name", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({ git_repo: ({ cwd }) => ({ worktrees: cwd === a ? [{ path: `${a}-feature`, branch: "f" }] : [], branches: [] }) });
  panel({ cwds: [a, b] });
  const row = (await screen.findByText("alpha-feature")).closest("li")!;
  expect(row.className).toBe("item tree nested");
  expect(row.previousElementSibling!.className).toBe("file-context");
  expect(row.previousElementSibling!.textContent).toBe("alpha");
  expect(document.querySelector(".nested-trees")).toBeTruthy();
  expect(screen.queryByText("beta", { selector: ".file-context" })).toBeNull();
});

test("collapsed Working trees shows each held tree under its agent", async () => {
  const cwd = folder("r");
  const slot = folder("wt-1");
  backend({
    git_repo: () => ({ worktrees: [{ path: slot, branch: "x" }], branches: [] }),
    browse_files: () => [],
  });
  panel({ cwds: [cwd], workers: [worker(1, { worktree: slot, branch: "x" }), worker(2, { worktree: folder("gone") }), worker(3)] });
  await screen.findByText("wt-1 x");
  fireEvent.click(heading("Working trees"));
  const row = (await screen.findByText("wt-1")).closest("li")!;
  expect(row.className).toBe("item tree nested-tree");
  expect(row.title).toBe(slot);
  expect(row.style.viewTransitionName).toBe(`tree-${slot.replace(/[^\w-]/g, "_")}`);
  expect(row.previousElementSibling!.className).toBe("agent-row");
  expect(document.querySelectorAll(".nested-tree")).toHaveLength(1);
  fireEvent.click(screen.getByRole("button", { name: "Show the files in wt-1" }));
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
});

test("Project context names each folder by its origin, and removes one", async () => {
  backend({ folder_repos: ({ paths }) => paths.map((p: string) => (p === "/ctx/one" ? "org/one" : null)) });
  const r = panel({ project: { project_contexts: [{ path: "/ctx/one", tmux_session: null }, { path: "/ctx/two", tmux_session: null }] } });
  expect(await screen.findByText("org/one")).toBeTruthy();
  expect(calls("folder_repos")).toEqual([{ paths: ["/ctx/one", "/ctx/two"] }]);
  expect(screen.getByText("two").closest("li")!.title).toBe("/ctx/two");
  const remove = screen.getByRole("button", { name: "Remove org/one from this project's context (the folder stays on disk)" });
  expect(remove.title).toBe("Remove org/one from this project's context (the folder stays on disk)");
  fireEvent.click(remove);
  expect(r.onRemoveProjectContext).toHaveBeenCalledWith("/ctx/one");
  expect(r.onAddContexts).not.toHaveBeenCalled();
  fireEvent.click(screen.getByRole("button", { name: "Show the files in two" }));
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
});

test("Project context keeps folder names when origins cannot be read, and asks nothing with no folders", async () => {
  backend({
    folder_repos: () => {
      throw "no git";
    },
  });
  const first = panel({ project: { project_contexts: [{ path: "/ctx/one", tmux_session: null }] } });
  await settle();
  expect(screen.getByText("one")).toBeTruthy();
  first.unmount();
  vi.mocked(invoke).mockClear();
  panel();
  await settle();
  expect(calls("folder_repos")).toEqual([]);
  expect(heading("Project context")).toBeTruthy();
});

test("Project context's + opens the Add project context dialog, with no tab named", () => {
  const r = panel();
  const add = screen.getByRole("button", { name: "Add project context" });
  expect(add.title).toBe("Add project context");
  expect(add.className).toBe("add");
  expect(add.closest("h3")!.textContent).toContain("Project context");
  fireEvent.click(add);
  expect(r.onAddContexts).toHaveBeenCalledTimes(1);
  expect(r.onAddContexts).toHaveBeenCalledWith();
});

test("Important files lists the folders' files, then added ones, each opening in the main area", async () => {
  const cwd = folder("r");
  backend({
    markdown_files: () => [
      { label: "README.md", path: `${cwd}/README.md` },
      { label: "CLAUDE.md (global)", path: "/home/.claude/CLAUDE.md" },
    ],
  });
  const r = panel({ cwds: [cwd], project: { files: [`${cwd}/README.md`, `${cwd}/docs/x.md`, "/elsewhere/y.md"] } });
  // README.md shows at once as an added file; the global CLAUDE.md only once the folder's files arrive.
  await screen.findByText("CLAUDE.md (global)");
  const labels = [...document.querySelectorAll(".item.file .label")].map((e) => e.textContent);
  expect(labels).toEqual(["README.md", "CLAUDE.md (global)", "x.md", "y.md"]);
  expect(document.querySelector(".file-context")).toBeNull();
  const button = (label: string) => screen.getByText(label, { selector: ".item.file .label" }).closest("button")!;
  expect(button("README.md").className).toBe("item file");
  expect(button("README.md").parentElement!.title).toBe(`${cwd}/README.md`);
  expect(button("x.md").parentElement!.className).toBe("artifact-row");
  fireEvent.click(button("README.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: `${cwd}/README.md`, label: "README.md", cwd });
  fireEvent.click(button("x.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: `${cwd}/docs/x.md`, label: "x.md", cwd });
  fireEvent.click(button("y.md"));
  expect(r.onView).toHaveBeenLastCalledWith({ session: "p", file: "/elsewhere/y.md", label: "y.md", cwd });
  const remove = screen.getByRole("button", { name: "Remove y.md from important files (the file stays on disk)" });
  expect(remove.title).toBe("Remove y.md from important files (the file stays on disk)");
  fireEvent.click(remove);
  expect(r.onRemoveFile).toHaveBeenCalledWith("/elsewhere/y.md");
  fireEvent.click(screen.getByRole("button", { name: "Add an important file" }));
  expect(r.onAddFile).toHaveBeenCalled();
  r.rerender({ session: "p", file: `${cwd}/README.md` });
  expect(button("README.md").getAttribute("aria-current")).toBe("true");
  expect(button("x.md").getAttribute("aria-current")).toBeNull();
  r.rerender({ session: "p", file: "/elsewhere/y.md" });
  expect(button("y.md").getAttribute("aria-current")).toBe("true");
  expect(button("README.md").getAttribute("aria-current")).toBeNull();
});

test("with several folders, important files sit under their folder's name and the global ones come last", async () => {
  const [a, b, c] = [folder("alpha"), folder("beta"), folder("gamma")];
  backend({
    markdown_files: ({ cwd }) => {
      if (cwd === c) throw "unreadable";
      return [
        { label: "README.md", path: `${cwd}/README.md` },
        { label: "CLAUDE.md (global)", path: "/home/.claude/CLAUDE.md" },
      ];
    },
  });
  panel({ cwds: [a, b, c], project: { files: [`${b}/notes.md`, "/elsewhere/y.md"] } });
  await screen.findAllByText("README.md");
  await settle();
  const list = [...document.querySelectorAll(".file-context, .item.file")].map((e) =>
    e.classList.contains("file-context") ? `[${e.textContent}]` : `${e.className}: ${e.textContent}`,
  );
  expect(list).toEqual([
    "[alpha]",
    "item file nested: README.md",
    "[beta]",
    "item file nested: README.md",
    "item file nested: notes.md",
    "item file: CLAUDE.md (global)",
    "item file: y.md",
  ]);
});

test("a session row's panel shows its idle note and its artifacts, with no + for files", async () => {
  backend({ session_artifacts: () => [{ title: "Plan", url: "https://claude.ai/a/1" }] });
  const session = { sessionId: "sid", cold: { minutes: 120, tokens: 150000 } } as Session;
  const r = panel({ session });
  expect(screen.getByText("Idle 2 h; the next message re-sends about 150,000 tokens.")).toBeTruthy();
  const plan = (await screen.findByText("Plan")).closest("button")!;
  expect(calls("session_artifacts")).toEqual([{ cwd: "sid", number: undefined, path: undefined, id: undefined }]);
  expect(plan.parentElement!.title).toBe("https://claude.ai/a/1");
  expect(plan.getAttribute("aria-current")).toBeNull();
  fireEvent.click(plan);
  expect(r.onView).toHaveBeenCalledWith({ session: "s", artifact: "https://claude.ai/a/1", label: "Plan" });
  fireEvent.click(screen.getByRole("button", { name: "Open in browser" }));
  expect(calls("open_url")).toEqual([{ url: "https://claude.ai/a/1" }]);
  r.rerender({ session: "s", artifact: "https://claude.ai/a/1" });
  expect(screen.getByText("Plan").closest("button")!.getAttribute("aria-current")).toBe("true");
  expect(screen.queryByRole("button", { name: "Add an important file" })).toBeNull();
  expect(screen.queryByText("Project context")).toBeNull();
  expect(screen.queryByRole("button", { name: "Add project context" })).toBeNull();
  fireEvent.click(heading("Artifacts"));
  expect((await screen.findByRole("button", { name: /^Artifacts/, expanded: false })).getAttribute("aria-label")).toBe("Artifacts, 1 hidden");
});

test("a session with no id asks for no artifacts", async () => {
  backend({ session_artifacts: () => [{ title: "Plan", url: "u" }] });
  panel({ session: { sessionId: null } as Session });
  await settle();
  expect(calls("session_artifacts")).toEqual([]);
  expect(screen.queryByText(/Idle/)).toBeNull();
});

test("a closed panel is inert", async () => {
  const r = panel({ selected: false });
  const slide = r.container.querySelector(".slide .slide") ?? r.container.querySelectorAll(".slide")[1];
  expect(slide!.getAttribute("data-open")).toBe("false");
  expect(slide!.hasAttribute("inert")).toBe(true);
});

test("a project with no folders fetches no pull requests and waits on Loading…", async () => {
  panel({ cwds: [] });
  await settle();
  expect(calls("pull_requests")).toEqual([]);
  expect(screen.getByText("Loading…")).toBeTruthy();
});

test("an answer that comes after the panel closed still updates the cache", async () => {
  const cwd = folder("r");
  let answer: (prs: PullRequest[]) => void = () => {};
  backend({ pull_requests: () => new Promise((r) => (answer = r)) });
  const r = panel({ cwds: [cwd] });
  await settle();
  r.unmount();
  await act(async () => answer([pr(1)]));
  expect(prCache.get(cwd)!.map((p) => p.number)).toEqual([1]);
  expect(r.onPrs).toHaveBeenCalledWith(cwd, [expect.objectContaining({ number: 1 })]);
});

test("Show all keeps the marks' column when a row has a mark", async () => {
  backend({ pull_requests: () => [pr(1, { checks: { state: "passed", failing: [] } }), pr(2, { involved: false })] });
  panel({ worktreePrsOnly: true });
  await screen.findByText("#1 b1");
  expect(screen.getByText("Show all").closest("button")!.querySelector("span.mark")).toBeTruthy();
});
