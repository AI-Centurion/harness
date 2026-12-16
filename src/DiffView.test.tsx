// The pull request page (DiffView in diff.tsx), rendered with Tauri's back end mocked: what it shows for each state of
// the pull request, and which commands its buttons send.
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, type Mock, test, vi } from "vitest";
import { DiffView } from "./diff";
import { QUEUE_ERROR_EVENT, QUEUE_LINK, QUEUE_LINK_EVENT, type QueueItem } from "./util";

type Handler = (args: any) => unknown;
type Props = Partial<Parameters<typeof DiffView>[0]>;

// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler> = {}) {
  handlers = { pull_request_diff: () => prd(), saved_pull_request_diff: () => null, pending_merge: () => null, ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const fail = (message: string) => () => {
  throw message;
};
// A promise the test settles by hand, for what shows while a command is still running.
function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

const prd = (over: Record<string, unknown> = {}) => ({
  number: 5,
  title: "Add things",
  headRefName: "feat-x",
  headRefOid: "aaa",
  baseRefName: "main",
  url: "https://github.com/acme/widgets/pull/5",
  state: "OPEN",
  isDraft: false,
  mergeable: "MERGEABLE",
  mergeStateStatus: "CLEAN",
  autoMergeRequest: null,
  autoMergeAllowed: false,
  reviewRequested: false,
  mine: true,
  createdAt: "2026-03-04T12:00:00Z",
  author: null,
  reviewers: null,
  checks: { state: "passed", failing: [] },
  body: "",
  files: [],
  commits: null,
  ...over,
});

const file = (over: Record<string, unknown> = {}) => ({ path: "a.txt", from: "a.txt", status: "", binary: false, add: 1, del: 2, lines: [], left: 0, ...over });

const worker = (id: number, over: Partial<QueueItem> = {}) =>
  ({ id, text: `item ${id}`, description: null, state: "working", branch: "feat-x", worker_pane: `%${id}`, step: null, agent_working: false, deklonk: null, kind: null, merged_prs: [], ...over }) as unknown as QueueItem;

let on: { onMerged: Mock<() => void>; onOpenPr: Mock<(number: number) => void>; onSent: Mock<() => void>; onWorker: Mock<(id: number) => void> };
let chat: { error: string | null; onOpen: Mock<() => void>; onStart: Mock<(text: string, images: string[], model?: string) => Promise<boolean>> };
function view(props: Props = {}) {
  on = { onMerged: vi.fn(), onOpenPr: vi.fn(), onSent: vi.fn(), onWorker: vi.fn() };
  chat = { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) };
  return render(<DiffView project="p" name="widgets" cwd="/src/widgets" number={5} workers={[]} production={false} multi={false} chat={chat} {...on} {...props} />);
}
const button = (name: string | RegExp) => screen.getByRole("button", { name });
const status = () => screen.getAllByRole("status").map((s) => s.textContent);

// jsdom has no ResizeObserver; the test fires the one the pinned bar registers.
let resizeBar: () => void;
let barObserver: { observe: Mock<(el: Element) => void>; disconnect: Mock<() => void> };

beforeEach(() => {
  barObserver = { observe: vi.fn(), disconnect: vi.fn() };
  vi.stubGlobal(
    "ResizeObserver",
    class {
      constructor(callback: () => void) {
        resizeBar = callback;
      }
      observe = barObserver.observe;
      disconnect = barObserver.disconnect;
    },
  );
  localStorage.clear();
  backend();
  // jsdom has no modal dialogs.
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => {
  vi.useRealTimers();
});

test("writes the pinned title and buttons' height to the page, again when it changes, and stops watching on close", async () => {
  const { unmount } = view();
  await screen.findByText(/Add things/);
  const page = screen.getByLabelText(/Changes in pull request/);
  const bar = document.querySelector<HTMLElement>(".pr-bar")!;
  expect(bar.contains(screen.getByRole("heading", { level: 2 }))).toBe(true);
  expect(bar.contains(button("Chat"))).toBe(true);
  expect(page.style.getPropertyValue("--pr-bar-height")).toBe("0px");
  expect(barObserver.observe).toHaveBeenCalledWith(bar);
  Object.defineProperty(bar, "offsetHeight", { value: 88 });
  resizeBar();
  expect(page.style.getPropertyValue("--pr-bar-height")).toBe("88px");
  unmount();
  expect(barObserver.disconnect).toHaveBeenCalled();
});

test("shows Loading until the pull request answers", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}) });
  view();
  expect(screen.getByText("Loading…")).toBeTruthy();
  await waitFor(() => expect(calls("saved_pull_request_diff")).toEqual([{ cwd: "/src/widgets", number: 5 }]));
});

test("shows the error when the first fetch fails", async () => {
  backend({ pull_request_diff: fail("no such pull request") });
  view();
  expect(await screen.findByText("no such pull request")).toBeTruthy();
  expect(calls("pull_request_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: undefined, id: undefined }]);
});

test("shows the saved view until the fetch answers, and a failed saved view changes nothing", async () => {
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: () => prd({ title: "Saved title" }) });
  view();
  expect(await screen.findByText(/Saved title/)).toBeTruthy();
  backend({ pull_request_diff: () => new Promise(() => {}), saved_pull_request_diff: fail("x") });
  view({ number: 6 });
  await waitFor(() => expect(calls("saved_pull_request_diff")).toContainEqual({ cwd: "/src/widgets", number: 6 }));
  expect(screen.getAllByText("Loading…")).toHaveLength(1);
});

test("keeps the last good view with the error above it when a refresh fails", async () => {
  backend({ pull_request_diff: () => prd({ isDraft: true }), ready_pull_request: () => null });
  view();
  await screen.findByText(/Add things/);
  handlers.pull_request_diff = fail("rate limited");
  fireEvent.click(button("Ready for review"));
  expect(await screen.findByText("Could not refresh this pull request: rate limited")).toBeTruthy();
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("#5 Add things");
});

test("names the repository with the number for a project with several folders", async () => {
  view({ multi: true });
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("widgets #5 Add things");
  expect(screen.getByLabelText("Changes in pull request widgets #5")).toBeTruthy();
});

test("shows the repository, branches, file counts, date and author", async () => {
  backend({
    pull_request_diff: () =>
      prd({ author: { login: "ann", name: "Ann Lee" }, files: [file({ add: 3, del: 1 }), file({ path: "b.txt", add: 4, del: 5 })] }),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  const facts = container.querySelector(".pr-facts")!;
  expect(facts.textContent).toContain("Repository acme/widgets");
  expect(facts.textContent).toContain("Branch main ← feat-x");
  expect(facts.textContent).toContain("2 files changed +7 −6");
  expect(facts.textContent).toContain(`Opened ${new Date("2026-03-04T12:00:00Z").toLocaleDateString(undefined, { dateStyle: "medium" })} by ann (Ann Lee)`);
  expect(container.querySelector(".pr-meta time")!.getAttribute("dateTime")).toBe("2026-03-04T12:00:00Z");
});

test("one file, an author with only a login, no author, and a URL off GitHub", async () => {
  backend({ pull_request_diff: () => prd({ author: { login: "bob" }, files: [file()] }) });
  const { container, unmount } = view();
  await screen.findByText(/Add things/);
  expect(container.querySelector(".pr-facts")!.textContent).toContain("1 file changed +1 −2");
  expect(container.querySelector(".pr-facts")!.textContent).toMatch(/ by bob$/);
  unmount();
  backend({ pull_request_diff: () => prd({ url: "https://example.com/pull/5" }) });
  const second = view();
  await screen.findByText(/Add things/);
  expect(second.container.querySelector(".pr-facts")!.textContent).not.toContain("Repository");
  expect(second.container.querySelector(".pr-facts")!.textContent).not.toContain(" by");
});

test("shows the tokens spent on the branch, weighted by price", async () => {
  backend({ pull_request_tokens: () => [1000, 200, 3000, 400] });
  const { container } = view();
  await waitFor(() => expect(container.querySelector(".pr-tokens")).toBeTruthy());
  const tokens = container.querySelector(".pr-tokens")!;
  expect(tokens.textContent).toBe("Tokens ~2.8K estimated");
  expect(tokens.getAttribute("title")).toBe(
    "4.6K tokens: 1K input · 200 output · 3K cache read · 400 cache write\n\nTokens used by the Claude sessions that worked on this branch. The estimate weights each kind of token by its price against input: cache reads count a tenth, cache writes 1.25 times and output 5 times.",
  );
  expect(calls("pull_request_tokens")).toEqual([{ cwd: "/src/widgets", number: undefined, path: "feat-x", id: undefined }]);
});

test("no tokens line when none were spent or the count failed", async () => {
  backend({ pull_request_tokens: () => [0, 0, 0, 0] });
  const { container, unmount } = view();
  await waitFor(() => expect(calls("pull_request_tokens")).toHaveLength(1));
  await act(async () => {});
  expect(container.querySelector(".pr-tokens")).toBeNull();
  unmount();
  backend({ pull_request_tokens: fail("no usage") });
  const second = view();
  await waitFor(() => expect(calls("pull_request_tokens")).toHaveLength(2));
  await act(async () => {});
  expect(second.container.querySelector(".pr-tokens")).toBeNull();
});

test("lists reviewers with their review state", async () => {
  backend({
    pull_request_diff: () =>
      prd({ reviewers: [{ login: "ann", name: "Ann", state: "CHANGES_REQUESTED" }, { name: "Core team", state: null }, { login: "", name: "", state: "APPROVED" }] }),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect([...container.querySelectorAll(".pr-reviewer")].map((r) => r.textContent)).toEqual(["ann (Ann) changes requested", "Core team asked"]);
});

test("says when there are no reviewers, and nothing when GitHub could not be asked", async () => {
  backend({ pull_request_diff: () => prd({ reviewers: [] }) });
  const { unmount } = view();
  expect(await screen.findByText("No reviewers")).toBeTruthy();
  unmount();
  backend();
  view();
  await screen.findByText(/Add things/);
  expect(screen.queryByText("No reviewers")).toBeNull();
  expect(screen.queryByText("Reviewers")).toBeNull();
});

test("renders the description without its HTML comments", async () => {
  backend({ pull_request_diff: () => prd({ body: "<!-- template\nnote -->\n\nFixes the **thing**.\n<!-- end -->" }) });
  const { container } = view();
  await screen.findByText(/Add things/);
  await waitFor(() => expect(container.querySelector(".pr-description")).toBeTruthy());
  expect(container.querySelector(".pr-description")!.textContent!.trim()).toBe("Fixes the thing.");
  expect(container.querySelector(".pr-description")!.textContent).not.toContain("template");
});

test("no description for a body of only comments", async () => {
  backend({ pull_request_diff: () => prd({ body: "  <!-- only -->  " }) });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect(container.querySelector(".pr-description")).toBeNull();
  expect(screen.getByText("This pull request changes no files.")).toBeTruthy();
});

test("opens and closes each file, showing what kind of change it is", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "new.txt", from: "old.txt", status: "renamed", lines: [{ kind: "add", text: "+hello", new: 1 }], left: 4 }),
          file({ path: "blob.bin", status: "added", binary: true }),
          file({ path: "empty.txt" }),
          file({ path: "cut.txt", left: 9 }),
        ],
      }),
    pull_request_file_diff: () => new Promise(() => {}),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  expect(screen.queryByText("This pull request changes no files.")).toBeNull();
  const renamed = button(/old\.txt → new\.txt/);
  expect(renamed.getAttribute("aria-expanded")).toBe("false");
  expect(renamed.textContent).toBe("▸old.txt → new.txtrenamed+1 −2");
  fireEvent.click(renamed);
  expect(renamed.getAttribute("aria-expanded")).toBe("true");
  expect(renamed.textContent).toContain("▾");
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+hello");
  expect(button("Show 4 more lines")).toBeTruthy();
  fireEvent.click(renamed);
  expect(container.querySelector(".diff-body")).toBeNull();
  expect(screen.queryByRole("button", { name: "Show 4 more lines" })).toBeNull();
  fireEvent.click(button(/blob\.bin/));
  expect(screen.getByText("Binary file, not shown.")).toBeTruthy();
  expect(button(/blob\.bin/).textContent).toBe("▾blob.binadded+1 −2");
  fireEvent.click(button(/empty\.txt/));
  expect(screen.getByText("No changes to the text.")).toBeTruthy();
  expect(button(/empty\.txt/).querySelector(".status")).toBeNull();
  expect(calls("pull_request_file_diff")).toEqual([]);
  fireEvent.click(button(/cut\.txt/));
  expect(screen.getByRole("status", { name: "Loading diff" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Load diff" })).toBeNull();
  expect(calls("pull_request_file_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: "cut.txt" }]);
  expect(container.querySelectorAll(".diff-body")).toHaveLength(0);
});

test("a file drawn in part loads its whole diff in place of the part", async () => {
  const whole = later<unknown>();
  const lines = [
    { kind: "add", text: "+one", new: 1 },
    { kind: "add", text: "+two", new: 2 },
  ];
  backend({ pull_request_diff: () => prd({ files: [file({ path: "big.ts", lines: lines.slice(0, 1), left: 1 })] }), pull_request_file_diff: () => whole.promise });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/big\.ts/));
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+one");
  fireEvent.click(button("Show 1 more line"));
  expect((button("Loading…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("pull_request_file_diff")).toEqual([{ cwd: "/src/widgets", number: 5, path: "big.ts" }]);
  await act(async () => whole.resolve({ file: file({ path: "big.ts", lines, left: 0 }) }));
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+one2+two");
  expect(container.querySelector(".diff-more")).toBeNull();
});

test("a file with no lines drawn says when its diff cannot be loaded, and can try again", async () => {
  backend({ pull_request_diff: () => prd({ files: [file({ path: "big.ts", left: 3 })] }), pull_request_file_diff: fail("HTTP 502") });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/big\.ts/));
  expect(await screen.findByText("Could not load the diff: HTTP 502")).toBeTruthy();
  expect(container.querySelector(".diff-body")).toBeNull();
  handlers.pull_request_file_diff = () => ({ file: null });
  fireEvent.click(button("Try again"));
  expect(await screen.findByText("The pull request no longer changes this file.")).toBeTruthy();
});

test("keeps the files of a refresh with the same head commit, and takes them from a new one", async () => {
  backend({ pull_request_diff: () => prd({ isDraft: true, files: [file({ path: "first.txt" })] }), ready_pull_request: () => null });
  view();
  await screen.findByText(/first\.txt/);
  handlers.pull_request_diff = () => prd({ isDraft: true, files: [file({ path: "second.txt" })] });
  fireEvent.click(button("Ready for review"));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  await act(async () => {});
  expect(screen.getByText(/first\.txt/)).toBeTruthy();
  handlers.pull_request_diff = () => prd({ isDraft: true, headRefOid: "bbb", files: [file({ path: "second.txt" })] });
  fireEvent.click(button("Ready for review"));
  expect(await screen.findByText(/second\.txt/)).toBeTruthy();
  expect(screen.queryByText(/first\.txt/)).toBeNull();
});

test("a merged pull request shows read-only", async () => {
  backend({ pull_request_diff: () => prd({ state: "MERGED", reviewRequested: true }) });
  view({ workers: [worker(7)] });
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("#5 Add things");
  expect(status()).toEqual(["Merged into main"]);
  for (const name of ["Merge", "LGTM", "Request changes", "Open the queue worker's log"]) expect(screen.queryByRole("button", { name })).toBeNull();
  expect(button("Open on GitHub")).toBeTruthy();
});

test("a closed pull request shows read-only", async () => {
  backend({ pull_request_diff: () => prd({ state: "CLOSED", mine: false }) });
  view();
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("#5 Add things");
  expect(status()).toEqual(["Closed"]);
  expect(screen.queryByRole("button", { name: /LGTM/ })).toBeNull();
});

test("with auto-merge on, says GitHub will merge it, and Cancel turns auto-merge off", async () => {
  const off = later();
  backend({ pull_request_diff: () => prd({ autoMergeRequest: {} }), disable_auto_merge: () => off.promise });
  view();
  expect(await screen.findByText("GitHub will merge this when its checks pass.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Merge" })).toBeNull();
  fireEvent.click(button("Cancel"));
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("disable_auto_merge")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => off.reject("not allowed"));
  expect(screen.getByText("not allowed")).toBeTruthy();
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test("auto-merge cancelled without an error reloads with no error", async () => {
  backend({ pull_request_diff: () => prd({ autoMergeRequest: {} }), disable_auto_merge: () => null });
  const { container } = view();
  fireEvent.click(await screen.findByRole("button", { name: "Cancel" }));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  expect(container.querySelector(".error")).toBeNull();
});

test("a clean pull request offers Merge with nothing blocking it", async () => {
  const { container } = view();
  const merge = (await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement;
  expect(merge.disabled).toBe(false);
  expect(screen.queryByRole("button", { name: "Update branch" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Merge when checks pass" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Ready for review" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Resolve conflicts" })).toBeNull();
  expect(container.querySelector(".actions > span.muted:not([role])")).toBeNull();
});

test.each([
  [{ isDraft: true }, "Draft"],
  [{ mergeable: "CONFLICTING" }, "Has conflicts"],
  [{ mergeStateStatus: "DIRTY" }, "Has conflicts"],
  [{ mergeStateStatus: "BLOCKED" }, "Blocked by branch rules"],
])("%o blocks Merge with %s", async (over, why) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  expect(((await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText(why)).toBeTruthy();
});

test("a deklonk item blocks Merge and links to its item, with no Deklonk button", async () => {
  const opened = vi.fn();
  addEventListener(QUEUE_LINK_EVENT, opened);
  view({ workers: [worker(9, { deklonk: 12, state: "queued" } as Partial<QueueItem>)] });
  expect(((await screen.findByRole("button", { name: "Merge" })) as HTMLButtonElement).disabled).toBe(true);
  expect(screen.getByText("Waiting for its deklonk ticket")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Deklonk" })).toBeNull();
  fireEvent.click(button("Open #12"));
  expect((opened.mock.calls[0][0] as CustomEvent).detail).toBe(`${QUEUE_LINK}12`);
  removeEventListener(QUEUE_LINK_EVENT, opened);
});

test("Deklonk adds a deklonk item and says so", async () => {
  backend({ add_finishing_item: () => "added" });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Deklonk" }));
  expect(await screen.findByText("Started a deklonk worker.")).toBeTruthy();
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "deklonk", number: 5, title: "Add things", branch: "feat-x", note: "", manual: true }]);
});

test("Deklonk says when the item exists already, and shows a failure", async () => {
  backend({ add_finishing_item: () => "skipped" });
  const { unmount } = view();
  fireEvent.click(await screen.findByRole("button", { name: "Deklonk" }));
  expect(await screen.findByText("This pull request already has a deklonk item.")).toBeTruthy();
  unmount();
  backend({ add_finishing_item: fail("queue is locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Deklonk" }));
  expect(await screen.findByText("queue is locked")).toBeTruthy();
});

test("no Deklonk button for a production project", async () => {
  view({ production: true });
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: "Deklonk" })).toBeNull();
});

test("Ready for review marks a draft ready and reloads, showing a failure", async () => {
  const ready = later();
  backend({ pull_request_diff: () => prd({ isDraft: true }), ready_pull_request: () => ready.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Ready for review" }));
  expect((button("Marking ready…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("ready_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => ready.reject("not yours"));
  expect(screen.getByText("not yours")).toBeTruthy();
  expect((button("Ready for review") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test("Merge when checks pass turns on auto-merge where branch rules hold the merge", async () => {
  const on = later();
  backend({
    pull_request_diff: () => prd({ autoMergeAllowed: true, mergeStateStatus: "BLOCKED", checks: { state: "pending", failing: [] } }),
    enable_auto_merge: () => on.promise,
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge when checks pass" }));
  expect((button("Turning on auto-merge…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("enable_auto_merge")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  await act(async () => on.reject("auto-merge is off"));
  expect(screen.getByText("auto-merge is off")).toBeTruthy();
  expect((button("Merge when checks pass") as HTMLButtonElement).disabled).toBe(false);
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test.each([
  { autoMergeAllowed: false, mergeStateStatus: "BLOCKED", checks: { state: "pending", failing: [] } },
  { autoMergeAllowed: true, mergeStateStatus: "CLEAN", checks: { state: "pending", failing: [] } },
  { autoMergeAllowed: true, mergeStateStatus: "BLOCKED", checks: { state: "passed", failing: [] } },
])("no auto-merge button for %o", async (over) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: "Merge when checks pass" })).toBeNull();
});

test("Update branch updates a branch behind its base, showing it is updating", async () => {
  const update = later();
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_pull_request_branch: () => update.promise });
  view();
  expect((await screen.findByRole("button", { name: "Update and merge" })).textContent).toBe("Update and merge");
  fireEvent.click(button("Update branch"));
  expect(status()).toEqual(["Updating the branch…"]);
  expect(screen.queryByRole("button", { name: "Cancel" })).toBeNull();
  expect(calls("update_pull_request_branch")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => update.reject("protected"));
  expect(screen.getByText("protected")).toBeTruthy();
  expect(button("Update and merge")).toBeTruthy();
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
});

test("Resolve conflicts adds a conflict item once per head commit", async () => {
  const added = later();
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), add_finishing_item: () => added.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect((button("Resolve conflicts") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "conflict", number: 5, title: "Add things", branch: "feat-x", note: "" }]);
  await act(async () => added.resolve("added"));
  expect(status()).toContain("Added to the front of the queue.");
});

test.each([
  ["started", "Started the existing conflict item."],
  ["skipped", "An agent is already resolving its conflicts."],
])("Resolve conflicts says %s", async (answer, said) => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "DIRTY" }), add_finishing_item: () => answer });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText(said)).toBeTruthy();
});

test("Resolve conflicts that fails shows why and can be pressed again", async () => {
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText("db locked")).toBeTruthy();
  expect((button("Resolve conflicts") as HTMLButtonElement).disabled).toBe(false);
});

test("Resolve conflicts goes to the worker kept on the pull request while its checks run", async () => {
  backend({ pull_request_diff: () => prd({ mergeable: "CONFLICTING" }), send_to_pane: () => null });
  view({ multi: true, workers: [worker(3, { state: "checks", worker_pane: null }), worker(4, { state: "working" }), worker(5, { state: "checks", worker_pane: "%55" })] });
  fireEvent.click(await screen.findByRole("button", { name: "Resolve conflicts" }));
  expect(await screen.findByText("Sent to the agent working on it.")).toBeTruthy();
  expect(calls("send_to_pane")).toEqual([{ pane: "%55", text: "In pull request widgets #5 (Add things, branch feat-x): Resolve conflicts." }]);
  expect(calls("add_finishing_item")).toEqual([]);
});

test("Merge asks to confirm; Cancel and Escape go back", async () => {
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  expect(button("Squash and merge into main")).toBeTruthy();
  expect(document.activeElement).toBe(button("Cancel"));
  expect(document.querySelector(".confirm")!.textContent).toBe("Squash and merge into mainCancel");
  fireEvent.click(button("Cancel"));
  expect(button("Merge")).toBeTruthy();
  fireEvent.click(button("Merge"));
  fireEvent.keyDown(button("Cancel"), { key: "Enter" });
  expect(button("Squash and merge into main")).toBeTruthy();
  fireEvent.keyDown(button("Cancel"), { key: "Escape" });
  expect(button("Merge")).toBeTruthy();
  expect(calls("cancel_wait_to_merge")).toEqual([]);
});

test.each([
  [{ checks: { state: "failed", failing: ["lint"] } }, " Checks are failing.", "Squash and merge into main"],
  [{ checks: { state: "pending", failing: [] }, mergeStateStatus: "BEHIND" }, " Checks are still running.", "Update, then squash and merge"],
  [{ checks: { state: "pending", failing: [] } }, "", "Squash and merge into main when checks pass"],
  [{ checks: { state: "passed", failing: [] }, mergeStateStatus: "BEHIND" }, "", "Update, then squash and merge"],
])("the confirm step for %o", async (over, note, label) => {
  backend({ pull_request_diff: () => prd(over) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /^(Merge|Update and merge)$/ }));
  expect(document.querySelector(".confirm")!.textContent).toBe(`${note}${label}Cancel`);
});

test("Squash and merge merges, queues the conflicts it found, and shows the merged note until closed", async () => {
  const merged = later<unknown>();
  backend({ merge_pull_request: () => merged.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main"));
  expect((button("Merging…") as HTMLButtonElement).disabled).toBe(true);
  expect((button("Cancel") as HTMLButtonElement).disabled).toBe(true);
  expect(calls("merge_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  await act(async () =>
    merged.resolve({ reviewer: "Reviewer said ok.", note: "Could not delete the branch.", conflicts: [{ number: 8, title: "Other", headRefName: "other", baseRefName: "main" }] }),
  );
  expect(screen.getByText(/This pull request was merged\./).textContent).toBe("This pull request was merged. Reviewer said ok. Could not delete the branch. Close");
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "conflict", number: 8, title: "Other", branch: "other", note: "" }]);
  await act(() => new Promise((r) => setTimeout(r, 3100)));
  expect(on.onMerged).not.toHaveBeenCalled();
  fireEvent.click(button("Close"));
  expect(on.onMerged).toHaveBeenCalledTimes(1);
}, 10000);

// The errors reported to the queue's error line while `run` runs.
async function queueErrors(run: () => Promise<void>) {
  const errors: string[] = [];
  const reported = (e: Event) => errors.push((e as CustomEvent<string>).detail);
  addEventListener(QUEUE_ERROR_EVENT, reported);
  try {
    await run();
  } finally {
    removeEventListener(QUEUE_ERROR_EVENT, reported);
  }
  return errors;
}

const conflict = { number: 8, title: "Other", headRefName: "other", baseRefName: "main" };

test("a conflict item a merge cannot queue shows why in the queue's error line", async () => {
  backend({ merge_pull_request: () => ({ reviewer: "", note: "", conflicts: [conflict] }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  const errors = await queueErrors(async () => {
    fireEvent.click(button("Squash and merge into main"));
    await screen.findByText(/This pull request was merged\./);
    await act(async () => {});
  });
  expect(errors).toEqual(["The conflict on #8 could not be queued for fixing: db locked"]);
});

test("a conflict item an update and merge cannot queue shows why in the queue's error line", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "merged", conflicts: [conflict] }), add_finishing_item: fail("db locked") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  const errors = await queueErrors(async () => {
    fireEvent.click(button("Update, then squash and merge"));
    await screen.findByText(/This pull request was merged\./);
    await act(async () => {});
  });
  expect(errors).toEqual(["The conflict on #8 could not be queued for fixing: db locked"]);
});

test("a merge with no note goes back to the terminal after three seconds", async () => {
  backend({ merge_pull_request: () => ({ reviewer: "", note: "", conflicts: [] }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  vi.useFakeTimers();
  fireEvent.click(button("Squash and merge into main"));
  await act(async () => {});
  expect(screen.getByText(/This pull request was merged\./).textContent).toBe("This pull request was merged.  ");
  expect(screen.queryByRole("button", { name: "Close" })).toBeNull();
  act(() => vi.advanceTimersByTime(2999));
  expect(on.onMerged).not.toHaveBeenCalled();
  act(() => vi.advanceTimersByTime(1));
  expect(on.onMerged).toHaveBeenCalledTimes(1);
});

test("a failed merge shows why and puts the focus back on Merge", async () => {
  backend({ merge_pull_request: fail("checks failing") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main"));
  expect(await screen.findByText("checks failing")).toBeTruthy();
  expect(document.activeElement).toBe(button("Merge"));
});

test("merging while checks run waits for them, and Cancel stops the wait", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), wait_to_merge: () => null, cancel_wait_to_merge: fail("gone") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main when checks pass"));
  expect(await screen.findByText("Waiting for checks…")).toBeTruthy();
  expect(calls("wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5, afterHead: "" }]);
  fireEvent.click(button("Cancel"));
  expect(calls("cancel_wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  expect(document.activeElement).toBe(button("Merge"));
});

test("a wait that cannot start shows why", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), wait_to_merge: fail("busy") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  fireEvent.click(button("Squash and merge into main when checks pass"));
  expect(await screen.findByText("busy")).toBeTruthy();
  expect(document.activeElement).toBe(button("Merge"));
});

test("Update, then squash and merge that merges at once shows the merged screen", async () => {
  backend({
    pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }),
    update_and_merge: () => ({ state: "merged", note: "Done.", conflicts: [{ number: 8, title: "Other", headRefName: "other", baseRefName: "main" }] }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect(status()).toEqual(["Updating the branch…"]);
  expect(await screen.findByText(/This pull request was merged\. Done\./)).toBeTruthy();
  expect(calls("update_and_merge")).toEqual([{ cwd: "/src/widgets", number: 5, head: "aaa" }]);
  expect(calls("add_finishing_item")).toHaveLength(1);
});

test("Update, then squash and merge with no note", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "merged" }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect((await screen.findByText(/This pull request was merged\./)).textContent).toBe("This pull request was merged.  ");
  expect(calls("add_finishing_item")).toEqual([]);
});

test("Update, then squash and merge that must wait says updating until the new head shows", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "wait" }), wait_to_merge: () => null });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  await waitFor(() => expect(calls("wait_to_merge")).toEqual([{ cwd: "/src/widgets", number: 5, afterHead: "aaa" }]));
  await waitFor(() => expect(button("Cancel")).toBeTruthy());
  expect(status()).toEqual(["Updating the branch…"]);
});

test("Update, then squash and merge that only scheduled the merge reloads", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: () => ({ state: "scheduled" }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  await waitFor(() => expect(calls("pull_request_diff")).toHaveLength(2));
  expect(button("Update and merge")).toBeTruthy();
});

test("Update, then squash and merge that fails shows why", async () => {
  backend({ pull_request_diff: () => prd({ mergeStateStatus: "BEHIND" }), update_and_merge: fail("cannot update") });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Update and merge" }));
  fireEvent.click(button("Update, then squash and merge"));
  expect(await screen.findByText("cannot update")).toBeTruthy();
  expect(document.activeElement).toBe(button("Update and merge"));
});

test("opening on a merge still waiting shows it waiting, and a reload finds it merged", async () => {
  const pending = [{ state: "waiting" }, { state: "waiting" }, { state: "merged", reviewer: "LGTM from the reviewer." }];
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [] } }), pending_merge: () => pending.shift() });
  view();
  expect(await screen.findByText("Waiting for checks…")).toBeTruthy();
  expect(calls("pending_merge")[0]).toEqual({ cwd: "/src/widgets", number: 5 });
  // The waiting state polls every 5 seconds.
  await waitFor(() => expect(screen.getByText(/This pull request was merged\. LGTM from the reviewer\./)).toBeTruthy(), { timeout: 12000 });
}, 15000);

test("a wait still going when reloaded leaves a confirm step alone", async () => {
  const first = later<unknown>();
  backend({ pending_merge: () => first.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Merge" }));
  await act(async () => first.resolve({ state: "waiting" }));
  expect(button("Squash and merge into main")).toBeTruthy();
});

test("opening on a merge that failed shows why", async () => {
  backend({ pending_merge: () => ({ state: "failed", error: "Required checks failed." }) });
  view();
  expect(await screen.findByText("Required checks failed.")).toBeTruthy();
  expect(button("Merge")).toBeTruthy();
});

test("a failed merge with no error shows no error line", async () => {
  backend({ pending_merge: () => ({ state: "failed" }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  await waitFor(() => expect(calls("pending_merge")).toHaveLength(1));
  await act(async () => {});
  expect(container.querySelector(".error")).toBeNull();
});

test("opening on a merge that finished shows the merged note", async () => {
  backend({ pending_merge: () => ({ state: "merged", note: "Branch kept." }) });
  view();
  expect((await screen.findByText(/This pull request was merged\./)).textContent).toBe("This pull request was merged. Branch kept. Close");
});

test("a pending-merge check that fails or finds nothing changes nothing", async () => {
  backend({ pending_merge: fail("db") });
  const { container, unmount } = view();
  await screen.findByRole("button", { name: "Merge" });
  await act(async () => {});
  expect(container.querySelector(".error")).toBeNull();
  unmount();
  backend({ pending_merge: () => ({ state: "other" }) });
  const second = view();
  await screen.findByRole("button", { name: "Merge" });
  await act(async () => {});
  expect(second.container.querySelector(".error")).toBeNull();
});

test.each([
  [{ reviewRequested: true, mine: true }, "LGTM", "approve_pull_request"],
  [{ reviewRequested: false, mine: false }, "Add me as reviewer and LGTM", "add_reviewer_and_approve"],
])("approving %o", async (over, label, cmd) => {
  const done = later();
  backend({ pull_request_diff: () => prd(over), [cmd]: () => done.promise });
  view();
  fireEvent.click(await screen.findByRole("button", { name: label }));
  expect((button("Approving…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls(cmd)).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => done.resolve(null));
  expect(screen.getByText("Approved")).toBeTruthy();
});

test("a failed approval shows why and offers it again; my own unrequested pull request offers none", async () => {
  backend({ pull_request_diff: () => prd({ reviewRequested: true }), approve_pull_request: fail("own pull request") });
  const { unmount } = view();
  fireEvent.click(await screen.findByRole("button", { name: "LGTM" }));
  expect(await screen.findByText("own pull request")).toBeTruthy();
  expect((button("LGTM") as HTMLButtonElement).disabled).toBe(false);
  unmount();
  backend();
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: /LGTM/ })).toBeNull();
});

test("Open on GitHub shows a failure and clears it on success", async () => {
  backend({ open_pull_request: fail("no browser") });
  const { container } = view();
  fireEvent.click(await screen.findByRole("button", { name: "Open on GitHub" }));
  expect(await screen.findByText("no browser")).toBeTruthy();
  handlers.open_pull_request = () => null;
  fireEvent.click(button("Open on GitHub"));
  await waitFor(() => expect(container.querySelector(".error")).toBeNull());
  expect(calls("open_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5 }, { cwd: "/src/widgets", number: 5 }]);
});

test("Request changes adds a change item, and closing the dialog puts the focus back", async () => {
  backend({ add_finishing_item: () => "added" });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Request changes" }));
  expect(screen.getByText("What should change in pull request #5?")).toBeTruthy();
  expect(screen.getByText("Added to the front of the project's queue.")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Rename it." } });
  fireEvent.click(button("Send"));
  await waitFor(() => expect(on.onSent).toHaveBeenCalledTimes(1));
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "change", number: 5, title: "Add things", branch: "feat-x", note: "Rename it." }]);
  expect(screen.queryByText("What should change in pull request #5?")).toBeNull();
  expect(document.activeElement).toBe(button("Request changes"));
  expect(localStorage.length === 0 || !JSON.stringify({ ...localStorage }).includes("Rename it.")).toBe(true);
});

test("Request changes goes to the worker kept on the pull request", async () => {
  backend({ send_to_pane: () => null });
  view({ workers: [worker(5, { state: "checks" })] });
  fireEvent.click(await screen.findByRole("button", { name: "Request changes" }));
  expect(screen.getByText("Sent to the agent working on this pull request.")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Rename it." } });
  fireEvent.click(button("Send"));
  await waitFor(() => expect(on.onSent).toHaveBeenCalledTimes(1));
  expect(calls("send_to_pane")).toEqual([{ pane: "%5", text: "In pull request #5 (Add things, branch feat-x): Rename it." }]);
});

test("shows each worker on the branch, and its icon opens the worker's log", async () => {
  view({
    workers: [
      worker(3, { description: "Fix it", step: "Running tests", agent_working: true }),
      worker(4, { state: "checks", text: "Second\nmore" }),
      worker(6, { branch: "other" }),
    ],
  });
  await screen.findByRole("button", { name: "Merge" });
  const rows = [...document.querySelectorAll(".busy-row:not(.checks-row)")];
  expect(rows.map((r) => r.textContent)).toEqual(["Running tests", "⏳"]);
  expect(rows[0].querySelector('[aria-label="Working"]')).toBeTruthy();
  expect(rows[1].querySelector('[aria-label="Waiting"]')).toBeTruthy();
  const logs = screen.getAllByRole("button", { name: "Open the queue worker's log" });
  expect(logs.map((b) => b.title)).toEqual(["Fix it", "Second"]);
  fireEvent.click(logs[1]);
  expect(on.onWorker).toHaveBeenCalledWith(4);
});

test("shows only the hourglass for a waiting agent, not its last step", async () => {
  view({ workers: [worker(4, { state: "checks", step: "Running git fetch", agent_working: false })] });
  await screen.findByRole("button", { name: "Merge" });
  const row = document.querySelector(".busy-row:not(.checks-row)")!;
  expect(row.querySelector('[aria-label="Waiting"]')).toBeTruthy();
  expect(row.textContent).toBe("⏳");
  expect(screen.queryByText("Running git fetch")).toBeNull();
});

test("lists the check runs without skipped ones, timed from first start to last finish", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        checks: {
          state: "passed",
          failing: [],
          runs: [
            { name: "build", state: "passed", step: "build", startedAt: "2026-01-01T10:00:00Z", completedAt: "2026-01-01T10:01:05Z" },
            { name: "lint", state: "failed", result: "cancelled", step: "lint", startedAt: "2026-01-01T10:00:30Z", completedAt: "2026-01-01T10:02:07Z" },
            { name: "deploy", state: "passed", result: "skipped", step: "deploy", startedAt: "2026-01-01T09:00:00Z", completedAt: "2026-01-01T12:00:00Z" },
            { name: "status", state: "passed", step: "status" },
          ],
        },
      }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  const row = container.querySelector(".checks-row")!;
  expect(row.textContent).toBe("2:07build: passedbuildlint: cancelledlintstatus: passedstatus");
  expect([...row.querySelectorAll(".check-run [aria-label]")].map((m) => m.getAttribute("aria-label"))).toEqual(["build: passed", "lint: cancelled", "status: passed"]);
});

test("times runs of an hour or more as hours, minutes and seconds", async () => {
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "passed", failing: [], runs: [{ name: "e2e", state: "passed", step: "e2e", startedAt: "2026-01-01T10:00:00Z", completedAt: "2026-01-01T11:02:03Z" }] } }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")!.textContent).toBe("1:02:03");
});

test("no timer before any run has started", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "pending", failing: [], runs: [{ name: "queued", state: "passed", step: "queued" }] } }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")).toBeNull();
  expect(container.querySelector(".checks-row")!.textContent).toBe("queued: passedqueued");
});

test("a running check shows its step and a timer that counts up each second", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "Date"] });
  vi.setSystemTime(new Date("2026-01-01T10:00:10Z"));
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "pending", failing: [], runs: [{ name: "test", state: "running", step: "Run vitest", startedAt: "2026-01-01T10:00:00Z", completedAt: null }] } }),
  });
  const { container, unmount } = view();
  await screen.findByRole("button", { name: "Merge" });
  await waitFor(() => expect(container.querySelector(".checks-row")!.textContent).toBe("0:10Run vitest"));
  expect(container.querySelector('[aria-label="test: running"]')).toBeTruthy();
  act(() => vi.advanceTimersByTime(2000));
  expect(container.querySelector(".checks-timer")!.textContent).toBe("0:12");
  unmount();
});

test("a start time in the future times as zero", async () => {
  vi.useFakeTimers({ toFake: ["setInterval", "Date"] });
  vi.setSystemTime(new Date("2026-01-01T10:00:00Z"));
  backend({
    pull_request_diff: () =>
      prd({ checks: { state: "pending", failing: [], runs: [{ name: "test", state: "running", step: "s", startedAt: "2026-01-01T10:05:00Z" }] } }),
  });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".checks-timer")!.textContent).toBe("0:00");
});

test("failed checks with no runs listed name the failing checks", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["lint", "test"] } }) });
  const { container } = view();
  await screen.findByRole("button", { name: "Merge" });
  expect(container.querySelector(".pr-meta > .muted")!.textContent).toBe("Checks failed: lint, test Checks failed: lint, test");
  expect(container.querySelector(".checks-row")).toBeNull();
});

test("failed checks with runs listed show the runs only", async () => {
  backend({ pull_request_diff: () => prd({ checks: { state: "failed", failing: ["lint"], runs: [{ name: "lint", state: "failed", step: "lint" }] } }) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByText(/Checks failed:/)).toBeNull();
});

test("a pull request in the commit list opens in place, or on GitHub with Command held", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        commits: [
          { oid: "c1", message: "Merge child", date: "2026-01-01T10:00:00Z", pr: { number: 7, title: "Child", url: "https://github.com/acme/widgets/pull/7" } },
          { oid: "c2", message: "Plain", date: "2026-01-01T11:00:00Z", pr: null },
        ],
      }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /2 commits/ }));
  fireEvent.click(screen.getByText(/#7 Child/), { metaKey: true });
  expect(calls("open_url")).toEqual([{ url: "https://github.com/acme/widgets/pull/7" }]);
  expect(on.onOpenPr).not.toHaveBeenCalled();
  fireEvent.click(screen.getByText(/#7 Child/));
  expect(on.onOpenPr).toHaveBeenCalledWith(7);
});

test("the commit list opens in place under its toggle, last on the page, and stays open on Escape or a click outside", async () => {
  backend({ pull_request_diff: () => prd({ commits: [{ oid: "c1", message: "Plain", date: "2026-01-01T11:00:00Z", pr: null }] }) });
  view();
  const toggle = await screen.findByRole("button", { name: /1 commit ▾/ });
  const meta = document.querySelector(".pr-meta")!;
  expect(meta.lastElementChild).toBe(toggle.parentElement);
  fireEvent.click(toggle);
  expect(toggle.textContent).toBe("1 commit ▴");
  expect(toggle.getAttribute("aria-expanded")).toBe("true");
  // The list follows the toggle inside the fact itself, not in a layer over the page.
  expect(toggle.nextElementSibling).toBe(meta.querySelector(".pr-commits-list"));
  fireEvent.keyDown(document, { key: "Escape" });
  fireEvent.pointerDown(document.body);
  expect(screen.getByText("Plain")).toBeTruthy();
  fireEvent.click(toggle);
  expect(screen.queryByText("Plain")).toBeNull();
  expect(toggle.textContent).toBe("1 commit ▾");
});

test("a merge of the base branch reads merged from it, with its date and no pull request", async () => {
  backend({
    pull_request_diff: () =>
      prd({ commits: [{ oid: "c1", message: "Merge branch 'main' into feat-x", date: "2026-01-01T10:00:00Z", fromBase: "main", pr: null }] }),
  });
  view();
  fireEvent.click(await screen.findByRole("button", { name: /1 commit/ }));
  const item = document.querySelector(".pr-commits-list li")!;
  expect(item.querySelector(".pr-commit-message")!.textContent).toBe("merged from main");
  expect(item.querySelector("time")!.getAttribute("dateTime")).toBe("2026-01-01T10:00:00Z");
  expect(item.querySelector("a")).toBeNull();
});

test("no commit list for an empty or missing list", async () => {
  backend({ pull_request_diff: () => prd({ commits: [] }) });
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: /commits?/ })).toBeNull();
});

test.each(["OPEN", "MERGED", "CLOSED"])("a %s pull request has Chat, which opens the chat dialog headed with its number and title", async (state) => {
  backend({ pull_request_diff: () => prd({ state }) });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Chat" }));
  expect(chat.onOpen).toHaveBeenCalled();
  const dialog = screen.getByRole("dialog");
  expect(dialog.textContent).toContain("#5 Add things");
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Why this?" } });
  fireEvent.click(screen.getByRole("button", { name: "Start" }));
  await waitFor(() => expect(chat.onStart).toHaveBeenCalled());
  expect(chat.onStart.mock.calls[0][0]).toMatch(/^About pull request #5 \(Add things, branch feat-x, .*\):\n\nWhy this\?$/);
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  expect(document.activeElement).toBe(button("Chat"));
});

const PIN_LABELS = ["Repository", "Branches", "Files changed", "Opened", "Tokens", "Reviewers", "Agents", "Checks", "Commits"];

test("Info lists every fact with a pin, all pinned by default, and closes on Escape", async () => {
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Info" }));
  const pins = screen.getAllByRole("button", { name: /^Pin / });
  expect(pins.map((p) => p.getAttribute("aria-label"))).toEqual(PIN_LABELS.map((l) => `Pin ${l}`));
  expect(pins.every((p) => p.getAttribute("aria-pressed") === "true")).toBe(true);
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("list", { name: "Pull request info" })).toBeNull();
});

test.each([
  ["OPEN", false],
  ["MERGED", true],
])("unpinning a fact on a %s pull request hides it from the page and saves it with closed %s", async (state, closed) => {
  backend({ pull_request_diff: () => prd({ state }), set_pr_pins: ({ id }: { id: string }) => (closed ? { open_unpinned: [], closed_unpinned: [id] } : { open_unpinned: [id], closed_unpinned: [] }) });
  view();
  const meta = () => document.querySelector(".pr-meta")!.textContent;
  await waitFor(() => expect(meta()).toContain("Repository acme/widgets"));
  fireEvent.click(button("Info"));
  fireEvent.click(button("Pin Repository"));
  expect(calls("set_pr_pins")).toEqual([{ closed, id: "repository", pinned: false }]);
  expect(meta()).not.toContain("Repository");
  expect(button("Pin Repository").getAttribute("aria-pressed")).toBe("false");
  // Still listed under Info.
  expect(screen.getByRole("list", { name: "Pull request info" }).textContent).toContain("Repository acme/widgets");
});

test("an open pull request hides only the facts unpinned for open pull requests", async () => {
  backend({ get_pr_pins: () => ({ open_unpinned: ["files"], closed_unpinned: ["repository"] }) });
  view();
  await waitFor(() => expect(document.querySelector(".pr-meta")!.textContent).not.toContain("files changed"));
  expect(document.querySelector(".pr-meta")!.textContent).toContain("Repository acme/widgets");
});

test("a closed pull request hides the facts unpinned for closed pull requests", async () => {
  backend({ pull_request_diff: () => prd({ state: "CLOSED" }), get_pr_pins: () => ({ open_unpinned: ["files"], closed_unpinned: ["repository"] }) });
  view();
  await waitFor(() => expect(document.querySelector(".pr-meta")!.textContent).not.toContain("Repository"));
  expect(document.querySelector(".pr-meta")!.textContent).toContain("files changed");
});

const switchOf = (path: RegExp) => button(path).parentElement!.querySelector<HTMLButtonElement>('[role="switch"]');

test("only a Markdown file that is still there has the code and document switch", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "README.md" }),
          file({ path: "docs/Guide.MARKDOWN" }),
          file({ path: "gone.md", status: "deleted" }),
          file({ path: "odd.md", binary: true }),
          file({ path: "a.txt" }),
        ],
      }),
  });
  view();
  await screen.findByText(/Add things/);
  expect(switchOf(/README\.md/)).toBeTruthy();
  expect(switchOf(/Guide\.MARKDOWN/)).toBeTruthy();
  expect(switchOf(/gone\.md/)).toBeNull();
  expect(switchOf(/odd\.md/)).toBeNull();
  expect(switchOf(/a\.txt/)).toBeNull();
});

test("the switch opens the file as its document at the head commit, and back to its changed lines", async () => {
  const text = later<string>();
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "docs/README.md", lines: [{ kind: "add", text: "+# Title", new: 1 }] })] }),
    pull_request_text: () => text.promise,
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  const toggle = switchOf(/README\.md/)!;
  expect(toggle.getAttribute("aria-checked")).toBe("false");
  expect(toggle.getAttribute("aria-label")).toBe("Show as document");
  expect(toggle.title).toBe("Show the document");
  fireEvent.click(toggle);
  expect(toggle.getAttribute("aria-checked")).toBe("true");
  expect(toggle.title).toBe("Show the changed lines");
  expect(button(/README\.md/).getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect(calls("pull_request_text")).toEqual([{ cwd: "/src/widgets", reference: "aaa", path: "docs/README.md" }]);
  await act(async () => text.resolve("# Title\n\nSome *words*."));
  expect(container.querySelector(".diff-document h1")!.textContent).toBe("Title");
  expect(container.querySelector(".diff-body")).toBeNull();
  fireEvent.click(toggle);
  expect(container.querySelector(".diff-document")).toBeNull();
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+# Title");
  // Closing the file keeps the document view for when it opens again.
  fireEvent.click(toggle);
  fireEvent.click(button(/README\.md/));
  expect(container.querySelector(".diff-document")).toBeNull();
  fireEvent.click(button(/README\.md/));
  await waitFor(() => expect(container.querySelector(".diff-document h1")).toBeTruthy());
});

test("a document that cannot be loaded says why, and a closed one drops its late answer", async () => {
  const late = later<string>();
  backend({ pull_request_diff: () => prd({ files: [file({ path: "a.md" }), file({ path: "b.md" })] }), pull_request_text: ({ path }) => (path === "a.md" ? late.promise : Promise.reject("Not Found")) });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(switchOf(/b\.md/)!);
  expect(await screen.findByText("Could not load the document: Not Found")).toBeTruthy();
  fireEvent.click(switchOf(/a\.md/)!);
  fireEvent.click(button(/a\.md/));
  await act(async () => late.resolve("# Late"));
  expect(container.querySelector(".diff-document")).toBeNull();
});

test("a document's relative image shows the repository's image at the head commit", async () => {
  backend({
    pull_request_diff: () => prd({ files: [file({ path: "docs/guide.md" })] }),
    pull_request_text: () => "![Shot](../img/shot.png)",
    pull_request_file_image: () => "data:image/png;base64,AAAA",
  });
  view();
  await screen.findByText(/Add things/);
  fireEvent.click(switchOf(/guide\.md/)!);
  expect(((await screen.findByAltText("Shot")) as HTMLImageElement).src).toBe("data:image/png;base64,AAAA");
  expect(calls("pull_request_file_image")).toEqual([{ cwd: "/src/widgets", reference: "aaa", path: "img/shot.png" }]);
});

test("an image file shows as an image: before and after when changed, one when added or deleted", async () => {
  backend({
    pull_request_diff: () =>
      prd({
        files: [
          file({ path: "new.png", from: "new.png", status: "added", binary: true }),
          file({ path: "old.gif", from: "old.gif", status: "deleted", binary: true }),
          file({ path: "logo2.webp", from: "logo.webp", status: "renamed", binary: true }),
          file({ path: "lfs.jpg", lines: [{ kind: "add", text: "+oid sha256:1", new: 1 }] }),
        ],
      }),
    pull_request_file_image: ({ reference, path }) => (path === "old.gif" ? Promise.reject("Not Found") : `data:image/png;base64,${reference}-${path}`),
  });
  const { container } = view();
  await screen.findByText(/Add things/);
  fireEvent.click(button(/new\.png/));
  expect(((await screen.findByAltText("new.png")) as HTMLImageElement).src).toBe("data:image/png;base64,aaa-new.png");
  fireEvent.click(button(/old\.gif/));
  expect(await screen.findByText(/\(image not shown: Not Found\)/)).toBeTruthy();
  fireEvent.click(button(/logo2\.webp/));
  expect(((await screen.findByAltText("logo.webp")) as HTMLImageElement).src).toBe("data:image/png;base64,main-logo.webp");
  expect(((await screen.findByAltText("logo2.webp")) as HTMLImageElement).src).toBe("data:image/png;base64,aaa-logo2.webp");
  expect([...container.querySelectorAll("figcaption")].map((c) => c.textContent)).toEqual(["Before", "After"]);
  expect(calls("pull_request_file_image")).toContainEqual({ cwd: "/src/widgets", reference: "main", path: "old.gif" });
  // A Git LFS pointer is text, so it shows as text.
  fireEvent.click(button(/lfs\.jpg/));
  expect(container.querySelector(".diff-body")!.textContent).toBe("1+oid sha256:1");
});
