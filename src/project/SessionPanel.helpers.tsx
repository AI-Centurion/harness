import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { beforeEach, vi } from "vitest";
import { readOpen, useQueueState } from "../app/useQueueState";
import { makeItem } from "../mock/fixtures";
import { calls } from "../test/invokeCalls";
import { defaultProjectAnswers, sampleProject } from "../test/projectFixtures";
import { FoldingProjectRow } from "./FoldingProjectRow.helpers";
import { type OpenTicketRow, prCache, type Project, type PullRequest, type QueueItem, type Row, type Session, type View, type Worker } from "../util";

type Handler = (args: any) => unknown;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
export function backend(handlers: Record<string, Handler> = {}) {
  const all: Record<string, Handler> = {
    ...defaultProjectAnswers,
    list_queue: () => [],
    list_all_queue: () => [],
    queue_ahead: () => null,
    get_expanded_work_rows: () => [],
    queue_paused: () => false,
    queue_working_limit: () => [1, 4],
    queue_full_limits: () => ({ agents: null, wip: null, trees: null }),
    ...handlers,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => all[cmd]?.(args)) as typeof invoke);
}

export { calls };

// Module state (collapsed groups, the told maps) is keyed by project and folder, so each test gets its own.
let n = 0;

export let id = "";

export const folder = (name: string) => `/t${n}/${name}`;

beforeEach(() => {
  n++;
  id = `proj${n}`;
  prCache.clear();
  localStorage.clear();
  backend();
});

export const pr = (number: number, over: Partial<PullRequest> = {}): PullRequest => ({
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

export const worker = (wid: number, over: Partial<Worker> = {}): Worker =>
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
    production: null,
    kind: null,
    merged_prs: [],
    ...over,
  }) as Worker;

const project = (over: Partial<Project> = {}): Project => sampleProject(id, over);

type Opts = {
  // Leave out onRenameWorker, as a sidebar that cannot rename does.
  noRename?: boolean;
  cwds?: string[];
  project?: Partial<Project>;
  session?: Session;
  view?: View | null;
  workers?: Worker[];
  openTicketRow?: OpenTicketRow | null;
  unread?: Set<string>;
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

export function panel(o: Opts = {}) {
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
      <FoldingProjectRow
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
        onStopServer={async () => null}
        onSettings={() => {}}
        onMetrics={() => {}}
        sessionsFetches={0}
        sessionsBusy={false}
        onToggleAutomatic={() => {}}
        productionQuality={false}
        accountTag={null}
        view={v}
        onView={cb.onView}
        onPrs={cb.onPrs}
        prHere={o.prHere ?? (() => true)}
        workers={q ? q.workerRows : o.workers}
        openTicketRow={o.openTicketRow}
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

// The pull request rows' names, each with the repository under it, if shown, with the headings and the lines over
// overlapping ones between them, in order.
export const prList = () =>
  [...document.querySelectorAll(".pr-list-heading .label, .pr-overlap > p, .item.pr")].map((e) => {
    if (e.matches(".label")) return `[${e.textContent}]`;
    if (e.matches("p")) return `(${e.textContent})`;
    return [".pr-name .sr-only", ".pr-repository"].flatMap((part) => e.querySelector(part)?.textContent ?? []).join(" in ");
  });

// An agent's row can carry the same branch name, so only the names of pull request rows are searched.
const prName = { selector: ".pr-name .sr-only" };
export const prButton = (name: string) => screen.getByText(name, prName).closest("button")!;

export const findPrRow = (name: string) => screen.findByText(name, prName);

export const marks = (name: string) => [...prButton(name).querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));

export const status = (name: string) => prButton(name).closest("li")!.querySelector(".pr-status-text")?.textContent ?? null;

export const heading = (text: string) => screen.getByRole("button", { name: text, expanded: true });

// The messages of the warning on the Pull requests heading (PrErrorsWarning), each after its repositories; none without it.
export const prErrors = () => [...document.querySelectorAll(".help-bubble p")].map((p) => p.textContent);

export const settle = () => act(async () => {});

// A running item of the test's project in every project's queue.
export const queued = (wid: number, over: Partial<QueueItem> = {}) => makeItem({ id: wid, project_id: id, state: "working", description: `item ${wid}`, worker_pane: `%${wid}`, ...over });
