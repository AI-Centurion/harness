import { afterEach, beforeEach, vi } from "vitest";
import { fireEvent, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { makeItem, makePr, makeProject, makeSession } from "../mock/fixtures";
import { CHATS, PEOPLE, makeShared, sharedAnswers, type Shared } from "../mock/shared";
import type { Whoami } from "../sharing";
import { prCache, prCacheAt, type QueueItem } from "../util";

export const project = makeProject;

export const session = makeSession;

export const pr = makePr;

// A working item, as most of these tests need, numbered and placed in a project.
export const item = (id: number, project_id: string, over: Partial<QueueItem> = {}) =>
  makeItem({ id, project_id, state: "working", text: `item ${id}`, agent_working: true, ...over });

export type Backend = {
  projects: ReturnType<typeof project>[];
  sessions?: ReturnType<typeof session>[];
  queue?: ReturnType<typeof item>[];
  // Each folder's pull requests and working trees as the sweep finds them.
  swept?: Record<string, ReturnType<typeof pr>[]>;
  trees?: Record<string, { path: string; branch: string | null }[]>;
  seen?: Record<string, number>;
  // The GitHub repository ("owner/name") each folder is a checkout of.
  origins?: Record<string, string>;
  // Whether a project's queue lists its items from `queue`; otherwise it is empty.
  listed?: boolean;
  // The conversation open_clarify returns.
  clarifyTalk?: ReturnType<typeof item>;
  // What get_project_state returns: the view last open in a project, as saved on the back end.
  state?: { view: unknown };
  // What whoami returns: who this window is. Unset, the call fails, and the window stays the owner's.
  me?: unknown;
  // The chats, answering the chat commands (mock/shared.ts). Unset, they fail, and the owner's window shows no chat, as
  // when sharing is off.
  shared?: Shared;
  // What get_settings returns. Unset, the call fails, and the app keeps its defaults.
  settings?: unknown;
  // Answers to other commands, by name.
  more?: Record<string, (args: Record<string, unknown>) => unknown>;
};

// Commands not listed here fail, as a call the Mac cannot answer.
export const serve = (b: Backend) =>
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    const cwd = (args as { cwd?: string } | undefined)?.cwd ?? "";
    switch (cmd) {
      case "list_projects":
        return b.projects;
      case "list_remote_sessions":
        return b.sessions ?? [];
      case "tmux_sessions":
        return [];
      case "list_queue":
        return b.listed ? (b.queue ?? []).filter((i) => i.project_id === (args as { project: string }).project) : [];
      case "queue_brief":
        return "";
      case "queue_history":
        return [];
      case "open_clarify":
        if (!b.clarifyTalk) throw new Error("not mocked: open_clarify");
        return b.clarifyTalk;
      case "list_all_queue":
        return b.queue ?? [];
      case "queue_ahead":
        return null;
      case "queue_paused":
        return false;
      case "queue_working_limit":
        return [4, 4];
      case "queue_full_limits":
        return { agents: null, wip: null, trees: null };
      case "get_seen":
        return b.seen ?? {};
      case "swept_pull_requests":
        if (!b.swept?.[cwd]) throw new Error("not a repository");
        return b.swept[cwd];
      case "git_repo":
        return { worktrees: b.trees?.[cwd] ?? [], branches: [] };
      case "checkout_folder": {
        const { paths, repo } = args as { paths: string[]; repo: string };
        return paths.find((p) => b.origins?.[p] === repo) ?? null;
      }
      case "open_url":
        return null;
      case "whoami":
        if (!b.me) throw new Error("not mocked: whoami");
        return b.me;
      case "get_settings":
        if (!b.settings) throw new Error("not mocked: get_settings");
        return b.settings;
      case "get_project_state":
        if (!b.state) throw new Error("not mocked: get_project_state");
        return b.state;
      default: {
        const answer = b.more?.[cmd] ?? (b.shared && sharedAnswers(b.shared)[cmd]);
        if (!answer) throw new Error(`not mocked: ${cmd}`);
        return answer(args as Record<string, unknown>);
      }
    }
  });

// The project open when the app starts; the queue loads only while one is.
export const select = (project: string | null, view: unknown = null) => localStorage.setItem("selection", JSON.stringify({ project, view }));

export const stored = () => JSON.parse(localStorage.getItem("selection") ?? "null");

beforeEach(() => {
  localStorage.clear();
  prCache.clear();
  prCacheAt.clear();
});

afterEach(() => {
  vi.unstubAllGlobals();
  prCache.clear();
  prCacheAt.clear();
});

// The project's name button in the sidebar; the open project's name shows in other places too.
export const rowOf = (name: string) => screen.getAllByText(name).find((e) => e.matches("button.name"))!;

// The project's red count, as its label reads; null while it has none.
export const countOf = (name: string) => {
  const badge = rowOf(name).querySelector(".waiting");
  return badge ? { label: badge.getAttribute("aria-label"), text: badge.textContent, blocked: badge.classList.contains("blocked") } : null;
};

export const settle = async (name: string, check: () => void) => {
  await screen.findAllByText(name);
  await waitFor(check);
};

// What a click on another project opens.
export const click = (name: string) => fireEvent.click(rowOf(name));

export const restored = (id: string) => vi.mocked(invoke).mock.calls.some(([c, a]) => c === "get_project_state" && (a as { id: string }).id === id);

// The mock's four chats, about `contexts`: Queue jump (Daniel and Priya invited), Billing launch (Daniel invited),
// Site copy (nobody) and Weekly review, whose context is All (nobody), as `me` sees them.
export function chatsFor(me: Whoami, contexts = [["p1"], ["p1", "p2"], ["p3"]], sharing = true) {
  const s = makeShared(me, PEOPLE, undefined, CHATS.map((c, i) => ({ ...c, info: { ...c.info, projects: contexts[i] ?? [] } })));
  s.sharing = sharing;
  return s;
}

export const called = (cmd: string) => vi.mocked(invoke).mock.calls.some(([c]) => c === cmd);

export const THREE = [project("p1", "Alpha"), project("p2", "Beta"), project("p3", "Gamma")];

export const listed = (name: string) => screen.queryAllByText(name).some((e) => e.matches("button.name"));

// Chat switches: the tabs of the open chats, and the queue item open in the main pane.
// A tab's name is the chat's title, then "N unread" while it has unread lines (jsdom leaves out the space).
export const tab = async (title: string) => fireEvent.click(await screen.findByRole("tab", { name: (name) => name === title || /^ ?\d+ unread$/.test(name.slice(title.length)) && name.startsWith(title) }));

export const queued = (id: number, project_id: string) => item(id, project_id, { state: "queued", agent_working: false });
