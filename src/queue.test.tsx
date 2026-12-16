// The queue's middle-pane brief (BriefView), with its model, persona and size menus (ItemBadges), and the archive
// dialog (ArchiveItemDialog), rendered with Tauri's back end mocked: what each shows for every state of the item, and which commands its buttons send.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { makeItem, makeProject } from "./mock/fixtures";
import { ArchiveItemDialog, BriefView } from "./queue";

const item = makeItem;

const project = (id: string, name: string, archived = false) => makeProject(id, name, { archived });

type Handler = (args: any) => unknown;
// Each command answers from `handlers`; a handler that throws rejects. Unlisted commands resolve to undefined.
let handlers: Record<string, Handler> = {};
function backend(over: Record<string, Handler> = {}) {
  handlers = { queue_history: () => [], queue_brief: () => "", ...over };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
// A promise the test settles by hand, for what shows while a command is still running.
function later<T = unknown>() {
  let resolve!: (v: T) => void;
  let reject!: (e: unknown) => void;
  const promise = new Promise<T>((res, rej) => ((resolve = res), (reject = rej)));
  return { promise, resolve, reject };
}

const settle = () => act(async () => {});
const btn = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;
const noBtn = (name: string | RegExp) => expect(screen.queryByRole("button", { name })).toBeNull();
const h3s = () => screen.queryAllByRole("heading", { level: 3 }).map((h) => h.textContent);

beforeEach(() => {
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
afterEach(() => vi.unstubAllGlobals());

// --- BriefView ---

type BriefProps = Parameters<typeof BriefView>[0];
const briefProps = (over: Partial<BriefProps> = {}): BriefProps => ({
  item: item(),
  error: null,
  personas: null,
  projects: [],
  call: vi.fn(async () => true),
  running: undefined,
  chat: { error: null, onOpen: vi.fn(), onStart: vi.fn(async () => true) },
  onDelete: vi.fn(),
  onArchive: vi.fn(),
  onMoved: vi.fn(),
  onPr: vi.fn(),
  ...over,
});
async function brief(over: Partial<BriefProps> = {}) {
  const p = briefProps(over);
  const r = render(<BriefView {...p} />);
  await settle();
  const rerender = async (more: Partial<BriefProps>) => {
    r.rerender(<BriefView {...p} {...more} />);
    await settle();
  };
  return { ...r, p, rerender };
}
const stateLine = () => document.querySelector(".queue-state")!;

test("a working or triaging item shows the full brief and no working strip", async () => {
  backend({ queue_brief: () => "The **plan**" });
  const { container, rerender } = await brief({ item: item({ state: "working", step: "Reading files" }) });
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Do the thing");
  expect(h3s()).toContain("Ticket");
  expect(container.querySelector(".brief strong")!.textContent).toBe("plan");
  expect(container.querySelector(".brief-working")).toBeNull();
  expect(container.textContent).not.toContain("Agent is working");
  expect(container.textContent).toContain("Do the thing");
  await rerender({ item: item({ state: "triaging" }) });
  expect(container.querySelector(".brief-working")).toBeNull();
  expect(container.textContent).not.toContain("Agent is working");
});

test("the state line names the state, the category and the overnight and paused marks", async () => {
  const { rerender } = await brief();
  expect(stateLine().className).toBe("queue-state queued");
  expect(stateLine().textContent).toBe("Queued");
  await rerender({ item: item({ category: "bug", overnight: true, paused: true }) });
  expect([...stateLine().querySelectorAll("span")].map((s) => [s.className, s.textContent])).toEqual([
    ["queue-kind kind-bug", "Bug"],
    ["queue-kind kind-overnight", "Overnight"],
    ["queue-kind kind-paused", "Paused"],
  ]);
  await rerender({ item: item({ state: "review", category: "chore" }) });
  expect(stateLine().className).toBe("queue-state review");
  expect(stateLine().textContent).toBe("Waiting to mergeChore");
});

test("a queued or held item shows its menus; other states do not", async () => {
  const { rerender } = await brief();
  expect(screen.getByRole("combobox", { name: "Model" })).toBeTruthy();
  await rerender({ item: item({ state: "hold" }) });
  expect(screen.getByRole("combobox", { name: "Persona" })).toBeTruthy();
  await rerender({ item: item({ state: "failed" }) });
  expect(screen.queryByRole("combobox", { name: "Model" })).toBeNull();
});

// --- ItemBadges, through BriefView ---

const menu = (name: string) => screen.queryByRole("combobox", { name }) as HTMLSelectElement | null;
const options = (name: string) => [...menu(name)!.options].map((o) => [o.value, o.textContent]);
const persona = (name: string) => ({ name, description: "", model: "", tools: "", body: "", role: "" });

test("an item without a model offers No model and every model; one with a model offers only the models", async () => {
  const { p, rerender } = await brief();
  expect(menu("Model")!.className).toBe("queue-badge model");
  expect(menu("Model")!.title).toBe("Model");
  expect(menu("Model")!.value).toBe("");
  expect(options("Model")).toEqual([["", "No model"], ["fable", "fable"], ["opus", "opus"], ["sonnet", "sonnet"], ["haiku", "haiku"]]);
  fireEvent.change(menu("Model")!, { target: { value: "haiku" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "model", value: "haiku" });
  await rerender({ item: item({ model: "opus", model_reason: "Small change" }) });
  expect(menu("Model")!.value).toBe("opus");
  expect(menu("Model")!.title).toBe("Small change");
  expect(options("Model").map(([v]) => v)).toEqual(["fable", "opus", "sonnet", "haiku"]);
});

test("the persona menu lists the personas and keeps one that is no longer among them", async () => {
  const { p, rerender } = await brief();
  expect(menu("Persona")!.className).toBe("queue-badge");
  expect(menu("Persona")!.value).toBe("");
  expect(options("Persona")).toEqual([["", "No persona"]]);
  await rerender({ personas: [persona("reviewer"), persona("writer")] });
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["writer", "writer"]]);
  fireEvent.change(menu("Persona")!, { target: { value: "writer" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "persona", value: "writer" });
  await rerender({ personas: [persona("reviewer"), persona("writer")], item: item({ persona: "writer" }) });
  expect(menu("Persona")!.value).toBe("writer");
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["writer", "writer"]]);
  await rerender({ personas: [persona("reviewer")], item: item({ persona: "gone" }) });
  expect(options("Persona")).toEqual([["", "No persona"], ["reviewer", "reviewer"], ["gone", "gone"]]);
  expect(menu("Persona")!.value).toBe("gone");
  await rerender({ personas: null, item: item({ persona: "gone" }) });
  expect(options("Persona")).toEqual([["", "No persona"], ["gone", "gone"]]);
});

test("the size menu shows only on a sized item, and changes its size", async () => {
  const { p, rerender } = await brief();
  expect(menu("Size")).toBeNull();
  await rerender({ item: item({ size: "small" }) });
  expect(menu("Size")!.className).toBe("queue-badge");
  expect(menu("Size")!.value).toBe("small");
  expect(options("Size").map(([v]) => v)).toEqual(["paper cut", "small", "large", "x-large"]);
  fireEvent.change(menu("Size")!, { target: { value: "large" } });
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item", { id: 7, field: "size", value: "large" });
  expect(menu("Model")!.closest(".queue-badges")!.querySelectorAll("select").length).toBe(3);
});

test("an item waiting on checks or review links its pull request; one without a pull request, or in another state, does not", async () => {
  const pr = { pr_number: 12, pr_folder: "/src/x", pr_url: "https://github.com/a/b/pull/12" };
  const { p, rerender } = await brief({ item: item({ state: "checks", ...pr }) });
  fireEvent.click(screen.getByRole("link", { name: "Pull request #12" }));
  expect(p.onPr).toHaveBeenCalledWith(12, "/src/x");
  await rerender({ item: item({ state: "review", ...pr }) });
  expect(screen.getByRole("link", { name: "Pull request #12" })).toBeTruthy();
  await rerender({ item: item({ state: "review" }) });
  expect(screen.queryByRole("link")).toBeNull();
  await rerender({ item: item({ state: "work_failed", ...pr }) });
  expect(screen.queryByRole("link")).toBeNull();
});

test("a failed item shows its error; an item in another state does not", async () => {
  const { container, rerender } = await brief({ item: item({ state: "failed", error: "No ticket" }) });
  expect(container.querySelector("p.error")!.textContent).toBe("No ticket");
  await rerender({ item: item({ state: "work_failed", error: "Crashed" }) });
  expect(container.querySelector("p.error")!.textContent).toBe("Crashed");
  await rerender({ item: item({ state: "work_failed" }) });
  expect(container.querySelector("p.error")).toBeNull();
  await rerender({ item: item({ state: "stopped", error: "Crashed" }) });
  expect(container.querySelector("p.error")).toBeNull();
});

test("a queued item's buttons, in order", async () => {
  await brief();
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Request changes", "Overnight", "Pause", "Do it now", "Archive", "Delete"]);
  expect(btn("Request changes").className).toBe("primary");
  expect(btn("Delete").className).toBe("close");
});

test("Request changes holds a queued item", async () => {
  const { p } = await brief();
  fireEvent.click(btn("Request changes"));
  expect(p.call).toHaveBeenCalledTimes(1);
  expect(p.call).toHaveBeenLastCalledWith("hold_queue_item", { id: 7 });
});

test("an item waiting on its checks is marked done or failed, or sent back to the queue", async () => {
  const { p } = await brief({ item: item({ state: "checks" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Mark done", "Mark failed", "Back to queue", "Archive", "Delete"]);
  for (const [name, to] of [["Mark done", "done"], ["Mark failed", "failed"], ["Back to queue", "queued"]]) {
    fireEvent.click(btn(name));
    expect(p.call).toHaveBeenLastCalledWith("leave_checks", { id: 7, to });
  }
});

test("Overnight and Pause toggle the item", async () => {
  const { p, rerender } = await brief();
  expect(btn("Overnight").getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(btn("Overnight"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_overnight", { id: 7, on: true });
  expect(btn("Pause").getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(btn("Pause"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_paused", { id: 7, on: true });
  await rerender({ item: item({ overnight: true, paused: true }) });
  const overnight = btn("Overnight: starts after 3 am when the queues are empty");
  expect(overnight.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(overnight);
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_overnight", { id: 7, on: false });
  expect(btn("Resume").getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(btn("Resume"));
  expect(p.call).toHaveBeenLastCalledWith("set_queue_item_paused", { id: 7, on: false });
});

test("Do it now starts the item, and says Starting… while that command runs", async () => {
  const { p, rerender } = await brief();
  fireEvent.click(btn("Do it now"));
  expect(p.call).toHaveBeenLastCalledWith("start_queue_item_now", { id: 7 });
  await rerender({ running: "start_queue_item_now" });
  expect(btn("Starting…").disabled).toBe(true);
  await rerender({ running: undefined });
  expect(btn("Do it now").disabled).toBe(false);
});

test("Do it now stays Starting… and disabled while the back end starts the item's worker", async () => {
  await brief({ item: item({ id: 7, state: "queued", starting: true }) });
  expect(btn("Starting…").disabled).toBe(true);
});

test("while any command runs on a queued item, its buttons and menus are disabled and Do it now keeps its name", async () => {
  await brief({ running: "hold_queue_item", projects: [project("p", "This one"), project("q", "Other")] });
  expect(screen.getAllByRole<HTMLButtonElement>("button").map((b) => [b.textContent, b.disabled])).toEqual([
    ["Request changes", true],
    ["Overnight", true],
    ["Pause", true],
    ["Do it now", true],
    ["Archive", true],
    ["Delete", true],
  ]);
  expect(screen.getAllByRole("combobox").map((s) => (s as HTMLSelectElement).disabled)).toEqual([true, true, true]);
});

test("while a command runs on an item in any other state, its buttons are disabled", async () => {
  const { rerender } = await brief({ running: "x", item: item({ state: "hold" }) });
  expect(btn("Cancel").disabled).toBe(true);
  for (const state of ["proposed", "checks", "failed", "work_failed"] as const) {
    await rerender({ running: "x", item: item({ state }) });
    expect(screen.getAllByRole<HTMLButtonElement>("button").filter((b) => !b.disabled).map((b) => [state, b.textContent])).toEqual([]);
  }
  // Done, the held item's buttons work again; Send to triage waits for a note.
  await rerender({ running: undefined });
  expect(screen.getAllByRole<HTMLButtonElement>("button").map((b) => [b.textContent, b.disabled])).toEqual([
    ["Cancel", false],
    ["Send to triage", true],
    ["Do it now", false],
    ["Archive", false],
    ["Delete", false],
  ]);
});

test("Move to project lists the other live projects and moves the item to the one picked", async () => {
  const projects = [project("p", "This one"), project("q", "Other"), project("r", "Old", true), project("s", "Third")];
  const call = vi.fn(async (_cmd: string, args: Record<string, unknown>) => args.project === "q");
  const { p, rerender } = await brief({ projects, call });
  const menu = screen.getByRole("combobox", { name: "Move to project" }) as HTMLSelectElement;
  expect(menu.value).toBe("");
  expect([...menu.options].map((o) => [o.value, o.textContent, o.disabled])).toEqual([
    ["", "Move to project…", true],
    ["q", "Other", false],
    ["s", "Third", false],
  ]);
  await act(async () => fireEvent.change(menu, { target: { value: "s" } }));
  expect(call).toHaveBeenLastCalledWith("move_queue_item_to_project", { id: 7, project: "s" });
  expect(p.onMoved).not.toHaveBeenCalled();
  await act(async () => fireEvent.change(menu, { target: { value: "q" } }));
  expect(p.onMoved).toHaveBeenCalledTimes(1);
  await rerender({ item: item({ state: "hold" }) });
  expect(screen.getByRole("combobox", { name: "Move to project" })).toBeTruthy();
  await rerender({ item: item({ state: "proposed" }) });
  expect(screen.queryByRole("combobox", { name: "Move to project" })).toBeNull();
});

test("a held item's buttons, and Cancel clears the note and puts it back", async () => {
  const { p } = await brief({ item: item({ state: "hold" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Send to triage", "Do it now", "Archive", "Delete"]);
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  expect(box.id).toBe("brief-note");
  fireEvent.change(box, { target: { value: "Shorter" } });
  expect(btn("Send to triage").disabled).toBe(false);
  fireEvent.change(box, { target: { value: "   " } });
  expect(btn("Send to triage").disabled).toBe(true);
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.click(btn("Cancel"));
  expect(p.call).toHaveBeenLastCalledWith("unhold_queue_item", { id: 7 });
  expect(box.value).toBe("");
});

test("only Cmd or Ctrl with Enter sends the note, and not while composing", async () => {
  const { p } = await brief({ item: item({ state: "hold" }) });
  const box = screen.getByLabelText("What should change?");
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.keyDown(box, { key: "Enter" });
  fireEvent.keyDown(box, { key: "a", metaKey: true });
  fireEvent.keyDown(box, { key: "Enter", ctrlKey: true, isComposing: true });
  expect(calls("revise_queue_item")).toEqual([]);
  expect(p.call).not.toHaveBeenCalledWith("revise_queue_item", expect.anything());
  const enter = fireEvent.keyDown(box, { key: "Enter", ctrlKey: true });
  expect(enter).toBe(false);
  expect(p.call).toHaveBeenLastCalledWith("revise_queue_item", { id: 7, note: "Shorter" });
  await settle();
  expect((box as HTMLTextAreaElement).value).toBe("");
});

test("a note the back end refuses stays in the box", async () => {
  const call = vi.fn(async () => false);
  await brief({ item: item({ state: "hold" }), call });
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: " Shorter " } });
  await act(async () => fireEvent.click(btn("Send to triage")));
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 7, note: "Shorter" });
  expect(box.value).toBe(" Shorter ");
  expect(box.readOnly).toBe(false);
  expect(btn("Send to triage").disabled).toBe(false);
});

test("a note being sent is not sent twice", async () => {
  const sent = later<boolean>();
  const call = vi.fn(() => sent.promise);
  await brief({ item: item({ state: "hold" }), call });
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "Shorter" } });
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(box.readOnly).toBe(true);
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).toHaveBeenCalledTimes(1);
  await act(async () => sent.resolve(true));
  expect(box.readOnly).toBe(false);
});

test("a proposed item is added; failed and stopped items retry", async () => {
  const { p, rerender } = await brief({ item: item({ state: "proposed" }) });
  expect(btn("Add").className).toBe("primary");
  fireEvent.click(btn("Add"));
  expect(p.call).toHaveBeenLastCalledWith("confirm_queue_item", { id: 7 });
  await rerender({ item: item({ state: "failed" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Retry", "Archive", "Delete"]);
  fireEvent.click(btn("Retry"));
  expect(p.call).toHaveBeenLastCalledWith("retry_queue_item", { id: 7 });
  for (const state of ["work_failed", "stopped"] as const) {
    await rerender({ item: item({ state }) });
    fireEvent.click(btn("Retry"));
    expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 7 });
  }
  await rerender({ item: item({ state: "review" }) });
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Chat", "Archive", "Delete"]);
});

test("Archive and Delete call back", async () => {
  const { p } = await brief();
  fireEvent.click(btn("Archive"));
  expect(p.onArchive).toHaveBeenCalledTimes(1);
  expect(p.onDelete).not.toHaveBeenCalled();
  fireEvent.click(btn("Delete"));
  expect(p.onDelete).toHaveBeenCalledTimes(1);
});

test("shows what the user asked for, the changes asked for and the worker's report", async () => {
  const { container, rerender } = await brief({ item: item({ text: "Make it **blue**", note: "Not red", worker_report: "done\n#5" }) });
  expect(h3s()).toEqual(["What you asked for", "Changes asked for", "The worker's report", "Ticket"]);
  expect(container.querySelector("strong")!.textContent).toBe("blue");
  expect(screen.getByText("Not red").className).toBe("brief-text");
  expect(screen.getByText(/^done/).className).toBe("brief-text");
  await rerender({ item: item({ text: "", added_by: "Planner" }) });
  expect(h3s()).toEqual(["What a conversation added", "Ticket"]);
  expect(screen.getByText("Added without asking you, by the conversation “Planner”.").className).toBe("muted");
  expect(container.querySelector(".markdown, strong")).toBeNull();
});

test("shows each of the item's images, numbered", async () => {
  backend({ queue_image: ({ path }) => (path === "/a.png" ? "blob:a" : Promise.reject("gone")) });
  const { container } = await brief({ item: item({ images: ["/a.png", "/b.png"] }) });
  expect(container.querySelector(".brief-images img")!.getAttribute("alt")).toBe("Image 1");
  expect(screen.getByText("Image 2 not shown: gone")).toBeTruthy();
});

test("a clarify item says why it waits, by whether the triager asked questions", async () => {
  const questions = [{ question: "Which?", header: "Q", options: [], multiSelect: false }];
  const { rerender } = await brief({ item: item({ state: "clarify", clarify: questions }) });
  expect(h3s()[0]).toBe("Questions for you");
  expect(screen.getByText(/^The triager found this item unclear\./).className).toBe("muted");
  await rerender({ item: item({ state: "clarify" }) });
  expect(h3s()[0]).toBe("The ticket was wrong");
  expect(screen.getByText(/^A worker found that this ticket cannot be done/).className).toBe("muted");
  await rerender({ item: item({ state: "queued" }) });
  expect(h3s()[0]).toBe("What you asked for");
});

test("shows the brief, the model and why it was picked", async () => {
  backend({ queue_brief: () => "The **plan**" });
  const { container, rerender } = await brief({ item: item({ model: "opus", model_reason: "large" }) });
  expect(container.querySelector("strong")!.textContent).toBe("plan");
  expect(screen.getByText(/^Model:/).textContent).toBe("Model: opus — large");
  await rerender({ item: item({ model: "opus" }) });
  expect(screen.getByText(/^Model:/).textContent).toBe("Model: opus");
  await rerender({ item: item({ model_reason: "small" }) });
  expect(screen.getByText(/^Model:/).textContent).toBe("Model: small");
  await rerender({ item: item() });
  expect(screen.queryByText(/^Model:/)).toBeNull();
});

test("a triaged item says whether it may merge by itself and why", async () => {
  const { rerender } = await brief({ item: item({ description: "d", automerge: true, automerge_reason: "Tests cover it" }) });
  expect(screen.getByText(/^Auto-merge:/).textContent).toBe("Auto-merge: yes — Tests cover it");
  await rerender({ item: item({ description: "d" }) });
  expect(screen.getByText(/^Auto-merge:/).textContent).toBe("Auto-merge: no");
  await rerender({ item: item() });
  expect(screen.queryByText(/^Auto-merge:/)).toBeNull();
});

test("an empty brief says so, and a proposed item without a description says it is not written yet", async () => {
  const { rerender } = await brief({ item: item({ model: "opus" }) });
  expect(screen.getByText("No ticket.").className).toBe("muted");
  await rerender({ item: item({ state: "proposed", model: "opus" }) });
  expect(screen.getByText("Not written yet.").className).toBe("muted");
  expect(screen.queryByText(/^Model:/)).toBeNull();
  await rerender({ item: item({ state: "proposed", description: "Fix it" }) });
  expect(screen.getByText("No ticket.")).toBeTruthy();
});

test("a brief that cannot be read says why; it is read again when the item changes", async () => {
  backend({ queue_brief: () => Promise.reject("no file") });
  const { rerender } = await brief();
  expect(screen.getByText("The ticket could not be read: no file")).toBeTruthy();
  backend({ queue_brief: ({ id }) => `Brief ${id}` });
  await rerender({ item: item({ updated_at: "later" }) });
  expect(screen.getByText("Brief 7")).toBeTruthy();
  await rerender({ item: item({ id: 9 }) });
  expect(screen.getByText("Brief 9")).toBeTruthy();
  expect(calls("queue_brief")).toEqual([{ id: 7 }, { id: 7 }, { id: 9 }]);
});

test("a brief that arrives after the item changed is dropped", async () => {
  const first = later<string>();
  const second = later<string>();
  backend({ queue_brief: ({ id }) => (id === 7 ? first.promise : second.promise) });
  const { rerender } = await brief();
  await rerender({ item: item({ id: 9 }) });
  await act(async () => second.resolve("Brief 9"));
  await act(async () => first.resolve("Brief 7"));
  expect(screen.getByText("Brief 9")).toBeTruthy();
  expect(screen.queryByText("Brief 7")).toBeNull();
  const third = later<string>();
  backend({ queue_brief: ({ id }) => (id === 10 ? third.promise : "Brief 11") });
  await rerender({ item: item({ id: 10 }) });
  await rerender({ item: item({ id: 11 }) });
  await act(async () => third.reject("late"));
  expect(screen.getByText("Brief 11")).toBeTruthy();
  expect(screen.queryByText(/could not be read/)).toBeNull();
});

test("shows the error as an alert", async () => {
  const { rerender } = await brief({ error: "It broke" });
  expect(screen.getByRole("alert").textContent).toBe("It broke");
  expect(screen.getByRole("alert").className).toBe("error");
  await rerender({ error: null });
  expect(screen.queryByRole("alert")).toBeNull();
});

// --- ArchiveItemDialog ---

type ArchiveProps = Parameters<typeof ArchiveItemDialog>[0];
function archiveDialog(over: Partial<ArchiveProps> = {}) {
  const p: ArchiveProps = { item: item({ description: "Fix it" }), error: null, onArchive: vi.fn(async () => true), onClose: vi.fn(), ...over };
  const r = render(<ArchiveItemDialog {...p} />);
  return { ...r, p, dialog: r.container.querySelector("dialog")! };
}
const text = (dialog: HTMLElement) => dialog.querySelector("p")!.textContent;

test("the archive dialog opens on Cancel, and Cancel closes it without archiving", () => {
  const { p, dialog } = archiveDialog();
  expect(dialog.open).toBe(true);
  expect(screen.getByRole("dialog", { name: "Archive “Fix it”?" })).toBe(dialog);
  expect(text(dialog)).toBe("It leaves the queue and its working tree goes back to the pool.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Archive item"]);
  expect(btn("Archive item").hasAttribute("data-primary")).toBe(true);
  fireEvent.click(btn("Cancel"));
  expect(dialog.open).toBe(false);
  expect(p.onClose).toHaveBeenCalledTimes(1);
  expect(p.onArchive).not.toHaveBeenCalled();
});

test("the archive dialog says an item's agent is closed", () => {
  for (const state of ["working", "checks", "talking"] as const) {
    const { dialog, unmount } = archiveDialog({ item: item({ state }) });
    expect(text(dialog)).toBe("Its agent is closed. It leaves the queue and its working tree goes back to the pool.");
    unmount();
  }
});

test("archiving an item without a pull request shows Archiving… and closes", async () => {
  const done = later<boolean>();
  const { p, dialog } = archiveDialog({ onArchive: vi.fn(() => done.promise) });
  fireEvent.click(btn("Archive item"));
  expect(p.onArchive).toHaveBeenCalledWith(false);
  expect(btn("Archiving…").disabled).toBe(true);
  expect(btn("Cancel").disabled).toBe(true);
  // Escape does not close it while it archives.
  expect(fireEvent(dialog, new Event("cancel", { cancelable: true }))).toBe(false);
  await act(async () => done.resolve(true));
  expect(dialog.open).toBe(false);
  expect(p.onClose).toHaveBeenCalledTimes(1);
});

test("an archive that fails stays open with its buttons back and shows the error", async () => {
  const { dialog, rerender, p } = archiveDialog({ onArchive: vi.fn(async () => false), error: "Not now" });
  expect(dialog.querySelector(".error")!.textContent).toBe("Not now");
  await act(async () => fireEvent.click(btn("Archive item")));
  expect(dialog.open).toBe(true);
  expect(btn("Archive item").disabled).toBe(false);
  expect(fireEvent(dialog, new Event("cancel", { cancelable: true }))).toBe(true);
  rerender(<ArchiveItemDialog {...p} error={null} />);
  expect(dialog.querySelector(".error")).toBeNull();
});

test("an item with a pull request archives with it kept open or closed", async () => {
  const done = later<boolean>();
  const onArchive = vi.fn(() => done.promise);
  const { dialog } = archiveDialog({ item: item({ pr_number: 12 }), onArchive, error: "Earlier" });
  expect(text(dialog)).toBe("It leaves the queue and its working tree goes back to the pool. Pull request #12 can stay open or be closed on GitHub.");
  expect(screen.getAllByRole("button").map((b) => b.textContent)).toEqual(["Cancel", "Archive and close #12", "Archive, keep #12 open"]);
  expect(btn("Archive, keep #12 open").hasAttribute("data-primary")).toBe(true);
  expect(btn("Archive and close #12").hasAttribute("data-primary")).toBe(false);
  fireEvent.click(btn("Archive and close #12"));
  expect(onArchive).toHaveBeenLastCalledWith(true);
  expect(btn("Archiving…").disabled).toBe(true);
  expect(btn("Archive and close #12").disabled).toBe(true);
  expect(dialog.querySelector(".error")).toBeNull();
  await act(async () => done.resolve(false));
  fireEvent.click(btn("Archive, keep #12 open"));
  expect(onArchive).toHaveBeenLastCalledWith(false);
});

// --- Chat button, through BriefView ---

const chatButton = () => screen.queryByRole("button", { name: "Chat" });

test("only a review item shows Chat", async () => {
  const { rerender } = await brief({ item: item({ state: "review" }) });
  expect(chatButton()).toBeTruthy();
  for (const state of ["queued", "hold", "working", "checks", "failed", "proposed"] as const) {
    await rerender({ item: item({ state }) });
    expect(chatButton()).toBeNull();
  }
});

test("Chat is disabled while a command runs on the item", async () => {
  await brief({ item: item({ state: "review" }), running: "archive" });
  expect((chatButton() as HTMLButtonElement).disabled).toBe(true);
});

test("Chat opens the New chat dialog for the item, clearing the last error", async () => {
  const { p } = await brief({ item: item({ id: 77, state: "review", description: "Fix it" }) });
  expect(document.querySelector("dialog")).toBeNull();
  fireEvent.click(chatButton()!);
  expect(p.chat.onOpen).toHaveBeenCalledTimes(1);
  expect(screen.getByRole("heading", { name: /New chat/ })).toBeTruthy();
  expect(document.querySelector(".chat-subject")!.textContent).toBe("T77 Fix it");
});

test("the dialog shows the error of the last start", async () => {
  await brief({ item: item({ state: "review" }), chat: { error: "No room", onOpen: vi.fn(), onStart: vi.fn(async () => true) } });
  fireEvent.click(chatButton()!);
  expect(document.querySelector("dialog")!.textContent).toContain("No room");
});

test("sending starts the conversation with the item, what was asked for, its brief and the pull request ahead of the message", async () => {
  backend({ queue_brief: () => "Measure the pass" });
  const { p } = await brief({
    item: item({ id: 78, state: "review", description: "Time the pass", text: "How long does it take?", branch: "time-pass", pr_number: 12, pr_url: "https://example.test/pull/12" }),
  });
  fireEvent.click(chatButton()!);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Is it safe to merge?" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Start" })));
  const [text, images, model] = (p.chat.onStart as ReturnType<typeof vi.fn>).mock.calls[0];
  expect(text).toContain("T78 (Time the pass), in state review, branch time-pass, pull request #12 (https://example.test/pull/12)");
  expect(text).toContain("What was asked for:\nHow long does it take?");
  expect(text).toContain("The brief:\nMeasure the pass");
  expect(text.endsWith("\n\nIs it safe to merge?")).toBe(true);
  expect(images).toEqual([]);
  expect(model).toBe("opus");
});

test("the message names no branch or pull request an item lacks, and says when it has no brief", async () => {
  const { p } = await brief({ item: item({ id: 79, state: "review", branch: null, pr_number: 5, pr_url: null }) });
  fireEvent.click(chatButton()!);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Hi" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Start" })));
  const text = (p.chat.onStart as ReturnType<typeof vi.fn>).mock.calls[0][0];
  expect(text).toContain("in state review, pull request #5.");
  expect(text).not.toContain("branch");
  expect(text).toContain("The brief:\nNo brief.");
});

test("a bare review item names neither branch nor pull request", async () => {
  const { p } = await brief({ item: item({ id: 80, state: "review", branch: null, pr_number: null }) });
  fireEvent.click(chatButton()!);
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Hi" } });
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Start" })));
  expect((p.chat.onStart as ReturnType<typeof vi.fn>).mock.calls[0][0]).toContain("in state review.");
});

test("closing the dialog gives the focus back to Chat", async () => {
  await brief({ item: item({ state: "review" }) });
  fireEvent.click(chatButton()!);
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  expect(document.querySelector("dialog")).toBeNull();
  expect(document.activeElement).toBe(chatButton());
});

test("the dialog names the item's project, and none when the project is not listed", async () => {
  const { rerender } = await brief({ item: item({ state: "review" }), projects: [project("p", "Harness")] });
  fireEvent.click(chatButton()!);
  expect(screen.getByRole("heading", { name: "New chat for Harness" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
  await rerender({ projects: [] });
  fireEvent.click(chatButton()!);
  expect(screen.getByRole("heading", { name: /New chat for\s*$/ })).toBeTruthy();
});
