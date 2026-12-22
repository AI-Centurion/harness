import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, vi } from "vitest";
import { FoldingProjectRow } from "./FoldingProjectRow.helpers";
import { phoneLayout, prCache, type Project, type Session } from "../util";

type Handler = (args: any) => unknown;

export function backend(handlers: Record<string, Handler> = {}) {
  const all: Record<string, Handler> = {
    git_repo: () => ({ worktrees: [], branches: [] }),
    pull_requests: () => [],
    markdown_files: () => [],
    commented_pull_requests: () => [],
    pr_verdicts: () => [],
    clean_up_merged: () => null,
    ...handlers,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => all[cmd]?.(args)) as typeof invoke);
}

export let n = 0;

export let id = "";

beforeEach(() => {
  n++;
  id = `row${n}`;
  prCache.clear();
  localStorage.clear();
  backend();
});

afterEach(() => {
  vi.restoreAllMocks();
  phone(false);
});

// phoneLayout is the app's own MediaQueryList, read at each click; its `matches` is a getter, so it is shadowed.
export const phone = (on: boolean) => Object.defineProperty(phoneLayout, "matches", { value: on, configurable: true });

export const project = (over: Partial<Project> = {}): Project => ({
  id,
  name: "Proj",
  archived: false,
  hidden: false,
  created_at: "",
  updated_at: "",
  session_ids: [],
  project_contexts: [],
  files: [],
  account: null,
  account_kind: "claude",
  automatic: false,
  paused: false,
  below_line: false,
  production: false,
  dependabot_prs: false,
  dependabot_overrides: {},
  pr_visibility: {},
  usage: null,
  queue: 0,
  servers: [],
  ...over,
});

export const session = (over: Partial<Session> = {}): Session => ({
  pid: 1,
  bridgeSessionId: null,
  name: "Talk",
  cwd: `/t${n}/r`,
  working: false,
  asking: false,
  sessionId: null,
  tmuxSession: null,
  tmuxPane: null,
  fable: false,
  ...over,
});

type Props = Parameters<typeof FoldingProjectRow>[0];

export function row(over: Partial<Props> = {}) {
  const cb = {
    onSelect: vi.fn(),
    onRename: vi.fn(async (): Promise<string | null> => null),
    onArchive: vi.fn(async (): Promise<string | null> => null),
    onDelete: vi.fn(),
    onAddContexts: vi.fn(),
    onRemoveProjectContext: vi.fn(async (): Promise<string | null> => null),
    onAddFile: vi.fn(),
    onRemoveFile: vi.fn(async (): Promise<string | null> => null),
    onStopServer: vi.fn(async (): Promise<string | null> => null),
    onSettings: vi.fn(),
    onMetrics: vi.fn(),
    onToggleAutomatic: vi.fn(),
    onView: vi.fn(),
    onPrs: vi.fn(),
    prHere: () => true,
  };
  const props = (o: Partial<Props>): Props => ({
    project: project(),
    selected: false,
    rows: [],
    waiting: { questions: 0, prs: 0, blocked: false },
    unread: new Set(),
    sessionsFetches: 0,
    sessionsBusy: false,
    busy: false,
    productionQuality: false,
    accountTag: null,
    view: null,
    ...cb,
    ...o,
  });
  // The events that bubble out of the row, as React hands them to the sidebar.
  const outside = { onClick: vi.fn(), onKeyDown: vi.fn(), onMouseDown: vi.fn(), onContextMenu: vi.fn() };
  const el = (o: Partial<Props>) => (
    <ul className="sidebar" {...outside}>
      <FoldingProjectRow {...props(o)} />
    </ul>
  );
  const r = render(el(over));
  return { ...cb, ...r, outside, rerender: (o: Partial<Props>) => r.rerender(el({ ...over, ...o })) };
}

export const nameButton = () => document.querySelector<HTMLButtonElement>("button.name")!;

export const trigger = () => screen.getByRole("button", { name: "Actions for Proj" });

export const menu = () => screen.queryByRole("menu");

export const item = (name: string) => screen.getByRole("menuitem", { name });

export const settle = () => act(async () => {});

export const ariaLabels = (el: Element) => [...el.querySelectorAll("[aria-label]")].map((e) => e.getAttribute("aria-label"));
