// The timer pane and form for a timer that runs on GitHub.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { ON_THIS_MAC } from "../mock/timers";
import type { GitHubTimerResults } from "./githubResults";
import { TimerPane } from "./TimerPane";
import type { Timer } from "./timers";

let timer: Timer;
let results: GitHubTimerResults;
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const PULL_REQUEST = "https://github.com/o/r/pull/7";

function backend(over: Record<string, (a: any) => unknown> = {}) {
  const all: Record<string, (a: any) => unknown> = {
    list_timers: () => [timer],
    timer_runs: () => [],
    github_timer_results: () => [results],
    github_timer_options: () => ({ repositories: ["o/r", "o/site"], timezone: "Europe/Amsterdam" }),
    timer_secret_names: (a) => (a.repository === "o/r" ? ["LOGS_TOKEN"] : []),
    add_timer: (a) => ({ ...timer, ...a, id: 9 }),
    update_timer: (a) => ({ ...timer, ...a, pull_request: PULL_REQUEST }),
    ...over,
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string, a: any) => all[cmd]?.(a)) as typeof invoke);
}

beforeEach(() => {
  timer = { ...ON_THIS_MAC, id: 1, project: "p", cron: "0 7 * * *", prompt: "Check backups", paused: false, created: "2026-12-01T09:00:00Z", last_fired: null, next_fire: null, unread: 0, repository: "o/r", secrets: ["OLD_KEY"], timezone: "Asia/Tokyo" };
  results = { timer: 1, runs_this_week: 0, runs: [], findings: [], workflow_state: "active", error: null };
  vi.mocked(invoke).mockClear();
  backend();
});

const settle = () => act(async () => {});
async function open(id: number | "new" = 1, onOpen = vi.fn()) {
  render(<TimerPane project="p" id={id} onChat={vi.fn(async () => true)} onRun={vi.fn()} onOpen={onOpen} />);
  await settle();
  return onOpen;
}
const press = async (name: string) => {
  fireEvent.click(screen.getByRole("button", { name }));
  await settle();
};
const runsOn = () => screen.getByLabelText("Runs on") as HTMLSelectElement;
const choose = async (repository: string) => {
  fireEvent.change(runsOn(), { target: { value: repository } });
  await settle();
};
const has = (text: string | RegExp) => screen.queryByText((_, e) => e?.tagName === "P" && (typeof text === "string" ? e.textContent === text : text.test(e.textContent ?? ""))) !== null;

test("a new timer runs on this Mac unless a repository is chosen, whose secrets can then be ticked", async () => {
  await open("new");
  expect([...runsOn().options].map((o) => o.text)).toEqual(["This Mac", "GitHub: o/r", "GitHub: o/site"]);
  expect(runsOn().value).toBe("");
  expect(calls("timer_secret_names")).toEqual([]);
  await choose("o/r");
  expect(has(/time zone Europe\/Amsterdam/)).toBe(true);
  fireEvent.click(screen.getByRole("checkbox", { name: "LOGS_TOKEN" }));
  fireEvent.change(screen.getByRole("textbox", { name: "Prompt" }), { target: { value: "Check logs" } });
  await press("Add timer");
  expect(calls("add_timer")).toEqual([{ project: "p", cron: "0 * * * *", prompt: "Check logs", repository: "o/r", secrets: ["LOGS_TOKEN"] }]);
});

test("a secret the repository does not have is marked, and choosing another place drops the chosen secrets", async () => {
  await open();
  await press("Edit");
  expect(has("Loading the repository's secrets…")).toBe(false);
  expect(screen.getByRole("checkbox", { name: "OLD_KEY not in the repository" })).toHaveProperty("checked", true);
  fireEvent.click(screen.getByRole("checkbox", { name: "OLD_KEY not in the repository" }));
  expect(screen.queryByText("OLD_KEY")).toBeNull();
  await choose("o/site");
  expect(screen.getByText("The repository has no secrets.")).toBeTruthy();
  await choose("");
  await press("Save");
  expect(calls("update_timer")).toEqual([{ id: 1, cron: "0 7 * * *", prompt: "Check backups", repository: null, secrets: [] }]);
});

test("says the repository's secrets are loading until they come", async () => {
  backend({ timer_secret_names: () => new Promise(() => {}) });
  await open();
  await press("Edit");
  expect(has("Loading the repository's secrets…")).toBe(true);
});

test("a repository no longer in the project stays chosen, and what GitHub cannot answer is shown", async () => {
  timer = { ...timer, repository: "o/gone" };
  backend({ github_timer_options: () => Promise.reject("no project"), timer_secret_names: () => Promise.reject("offline") });
  await open();
  await press("Edit");
  expect(runsOn().value).toBe("o/gone");
  expect(has("Loading the repository's secrets…")).toBe(false);
  expect([has("no project"), has("offline")]).toEqual([true, true]);
});

test("shows where it runs, its secrets and its runs on GitHub, and no next run in another time zone", async () => {
  await open();
  expect(has("Runs on GitHub: o/r, Asia/Tokyo time. Secrets: OLD_KEY")).toBe(true);
  expect(has(/Next run|Last run/)).toBe(false);
  expect(screen.queryByRole("heading", { name: "Earlier runs on this Mac" })).toBeNull();
  fireEvent.click(screen.getByRole("link", { name: "All runs on GitHub" }));
  expect(calls("open_url")).toEqual([{ url: "https://github.com/o/r/actions/workflows/claude-timers.yml" }]);
});

test("a change says which pull request it waits for", async () => {
  await open();
  await press("Edit");
  await press("Save");
  expect(has("The last change takes effect once its pull request is merged.")).toBe(true);
  expect(screen.getByRole("link", { name: "pull request" }).getAttribute("href")).toBe(PULL_REQUEST);
});

test("a deleted timer stays without its buttons until its pull request is merged", async () => {
  backend({ delete_timer: () => ({ ...timer, removed: true, pull_request: PULL_REQUEST }) });
  const onOpen = await open();
  await press("Delete");
  await press("Delete timer");
  expect(onOpen).not.toHaveBeenCalled();
  expect(has("The timer is deleted once its pull request is merged.")).toBe(true);
  expect(["Edit", "Pause", "Delete"].map((name) => screen.queryByRole("button", { name }))).toEqual([null, null, null]);
});

test("a timer that moved to this Mac says where it runs until then, and one not published why", async () => {
  timer = { ...timer, repository: null, leaving_repository: "o/r", unpublished_changes: 1, last_fired: "2026-12-01T09:00:00Z" };
  await open();
  expect(has("Harness is opening a pull request in o/r for the last change.")).toBe(true);
  expect(has("Until that is merged it runs in o/r, and only then on this Mac.")).toBe(true);
});

test("a timer that moved to another repository says where it runs until then", async () => {
  timer = { ...timer, leaving_repository: "o/old", timezone: null, secrets: [] };
  await open();
  expect(has("Runs on GitHub: o/r")).toBe(true);
  expect(has("Until that is merged it runs in o/old, and only then in o/r.")).toBe(true);
  expect(has(/is opening a pull request/)).toBe(false);
});

test("a deleted timer that moved says nothing of where it runs", async () => {
  timer = { ...timer, removed: true, leaving_repository: "o/old" };
  await open();
  expect(has(/Runs on GitHub|Until that is merged/)).toBe(false);
});

test("a change that could not be published says why", async () => {
  timer = { ...timer, unpublished_changes: 1, publish_error: "GitHub refused" };
  await open();
  expect(has(/tries again every 2 minutes: GitHub refused$/)).toBe(true);
  expect(has(/is opening a pull request/)).toBe(false);
});

test("lists its open findings and last runs as links", async () => {
  results = {
    ...results,
    runs_this_week: 24,
    findings: [{ number: 7, title: "Disk is full", url: "https://github.com/o/r/issues/7", updated: "2026-12-01T09:00:00Z" }],
    runs: [null, "failure", "success", "timed_out"].map((conclusion, i) => ({ url: `https://github.com/o/r/actions/runs/${i}`, started: "2026-12-01T09:00:00Z", conclusion })),
  };
  await open();
  expect(has("24 runs in the last 7 days, 1 open finding, last run failed")).toBe(true);
  expect(screen.getByRole("link", { name: "#7 Disk is full" }).getAttribute("href")).toBe("https://github.com/o/r/issues/7");
  expect(screen.getAllByRole("link", { name: /2026/ }).map((a) => a.nextElementSibling?.textContent)).toEqual(["running", "failed", "succeeded", "timed out"]);
});

test("warns when GitHub switched the timers off, or when the results cannot be read", async () => {
  results = { ...results, workflow_state: "disabled_inactivity" };
  const { unmount } = render(<TimerPane project="p" id={1} onChat={vi.fn()} onRun={vi.fn()} onOpen={vi.fn()} />);
  await settle();
  expect(has(/switched this repository's timers off/)).toBe(true);
  expect(screen.getByRole("link", { name: "Switch the timers on again on GitHub" })).toBeTruthy();
  unmount();
  results = { ...results, error: "HTTP 403" };
  await open();
  expect(has("Results could not be read: HTTP 403")).toBe(true);
});

test("a timer GitHub switched off by hand says so, and results that cannot be read at all say why", async () => {
  results = { ...results, workflow_state: "disabled_manually" };
  const { unmount } = render(<TimerPane project="p" id={1} onChat={vi.fn()} onRun={vi.fn()} onOpen={vi.fn()} />);
  await settle();
  expect(has("Switched off on GitHub.")).toBe(true);
  unmount();
  backend({ github_timer_results: () => Promise.reject("gh is not signed in") });
  await open();
  expect(has("gh is not signed in")).toBe(true);
  expect(screen.getByRole("link", { name: "All runs on GitHub" })).toBeTruthy();
});

test("results say they are loading until GitHub answers, and a single failed run is marked", async () => {
  let answer: (results: GitHubTimerResults[]) => void = () => {};
  backend({ github_timer_results: () => new Promise((resolve) => (answer = resolve)) });
  await open();
  expect(has("Loading results…")).toBe(true);
  results = { ...results, workflow_state: null, runs: [{ url: "https://github.com/o/r/actions/runs/1", started: "2026-12-01T09:00:00Z", conclusion: "failure" }] };
  await act(async () => answer([results]));
  expect(has("Loading results…")).toBe(false);
  expect(screen.getByRole("heading", { name: "Last runs" })).toBeTruthy();
  expect(screen.getByText("failed").className).toBe("error");
  expect(screen.getByRole("link", { name: "All runs on GitHub" })).toBeTruthy();
});

test("a timer with no runs has no Last runs", async () => {
  await open();
  expect(screen.queryByRole("heading", { name: "Last runs" })).toBeNull();
});

test("a succeeded run is muted", async () => {
  results = { ...results, runs: [{ url: "https://github.com/o/r/actions/runs/1", started: "2026-12-01T09:00:00Z", conclusion: "success" }] };
  await open();
  expect(screen.getByText("succeeded").className).toBe("muted");
});

test("a first change on its way to GitHub names the timer's own repository", async () => {
  timer = { ...timer, unpublished_changes: 1 };
  await open();
  expect(has("Harness is opening a pull request in o/r for the last change.")).toBe(true);
});

test("a timer that ran on this Mac before keeps those runs under a heading of their own", async () => {
  timer = { ...timer, last_fired: "2026-12-01T09:00:00Z" };
  await open();
  expect(screen.getByRole("heading", { name: "Earlier runs on this Mac" })).toBeTruthy();
  expect(has("No runs yet.")).toBe(true);
  expect(has(/Last run/)).toBe(false);
});
