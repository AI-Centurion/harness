import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import type { QueueItem } from "../util";
import { item, backend, calls, later, h3s, brief, btn } from "./queue.helpers";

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

// --- Editing the ticket ---

const ticket = () => screen.queryByRole("button", { name: /Plan/ });
const box = () => screen.getByRole("textbox", { name: "Ticket" }) as HTMLTextAreaElement;

test("clicking the ticket of an item in Todo or Overnight opens it for editing", async () => {
  backend({ queue_brief: () => "## Plan\nDo it" });
  const { rerender } = await brief();
  fireEvent.click(ticket()!);
  expect(box().value).toBe("## Plan\nDo it");
  await rerender({ item: item({ id: 9, overnight: true, state: "failed" }) });
  fireEvent.click(ticket()!);
  expect(box().value).toBe("## Plan\nDo it");
});

test("Enter on the ticket opens it, but not Enter from inside it or another key", async () => {
  backend({ queue_brief: () => "## Plan\nSee [docs](https://x.invalid)" });
  await brief();
  fireEvent.keyDown(screen.getByRole("link"), { key: "Enter" });
  fireEvent.keyDown(ticket()!, { key: "a" });
  expect(screen.queryByRole("textbox", { name: "Ticket" })).toBeNull();
  fireEvent.keyDown(ticket()!, { key: "Enter" });
  expect(box().value).toBe("## Plan\nSee [docs](https://x.invalid)");
});

test("a click on a link in the ticket, or one that selects text, leaves it shown", async () => {
  backend({ queue_brief: () => "## Plan\nSee [docs](https://x.invalid)" });
  await brief();
  fireEvent.click(screen.getByRole("link"));
  vi.spyOn(window, "getSelection").mockReturnValueOnce({ toString: () => "Plan" } as Selection);
  fireEvent.click(ticket()!);
  expect(screen.queryByRole("textbox", { name: "Ticket" })).toBeNull();
});

test.each([
  ["running", { state: "working" }],
  ["starting", { starting: true }],
  ["with a pull request", { state: "checks" }],
  ["in review", { state: "review" }],
  ["archived", { archived_at: "2026-12-01" }],
  ["proposed", { state: "proposed", description: "d" }],
  ["waiting on questions", { state: "clarify" }],
] as const)("the ticket of an item %s is not clickable", async (_, over) => {
  backend({ queue_brief: () => "## Plan\nDo it" });
  await brief({ item: item(over as Partial<QueueItem>) });
  expect(screen.getByText("Plan")).toBeTruthy();
  expect(ticket()).toBeNull();
  expect(document.querySelector(".brief-ticket.editable")).toBeNull();
});

test("Save sends the edited ticket and closes the box once it is saved", async () => {
  backend({ queue_brief: () => "## Plan\nDo it" });
  const call = vi.fn(async () => false);
  await brief({ call });
  fireEvent.click(ticket()!);
  fireEvent.change(box(), { target: { value: "## Plan\nDo it better" } });
  await act(async () => btn("Save").click());
  expect(call).toHaveBeenCalledWith("edit_queue_brief", { id: 7, brief: "## Plan\nDo it better" });
  expect(box().value).toBe("## Plan\nDo it better");
  call.mockResolvedValueOnce(true);
  await act(async () => btn("Save").click());
  expect(screen.queryByRole("textbox", { name: "Ticket" })).toBeNull();
});

test("Cmd or Ctrl with Enter saves; Enter alone or while composing does not", async () => {
  backend({ queue_brief: () => "## Plan\nDo it" });
  const call = vi.fn(async () => false);
  await brief({ call });
  fireEvent.click(ticket()!);
  fireEvent.keyDown(box(), { key: "Enter" });
  fireEvent.keyDown(box(), { key: "Enter", metaKey: true, isComposing: true });
  expect(call).not.toHaveBeenCalled();
  await act(async () => fireEvent.keyDown(box(), { key: "Enter", metaKey: true }));
  await act(async () => fireEvent.keyDown(box(), { key: "Enter", ctrlKey: true }));
  expect(call).toHaveBeenCalledTimes(2);
});

test("an empty ticket cannot be saved, and nothing can while a command runs on the item", async () => {
  const call = vi.fn(async () => true);
  const { rerender } = await brief({ call });
  fireEvent.click(screen.getByRole("button", { name: "No ticket." }));
  expect(box().value).toBe("");
  fireEvent.change(box(), { target: { value: "  \n" } });
  expect(btn("Save").disabled).toBe(true);
  await act(async () => fireEvent.keyDown(box(), { key: "Enter", metaKey: true }));
  fireEvent.change(box(), { target: { value: "Do it" } });
  expect(btn("Save").disabled).toBe(false);
  await rerender({ running: "edit_queue_brief" });
  expect(btn("Save").disabled).toBe(true);
  expect(btn("Cancel").disabled).toBe(true);
  expect(box().readOnly).toBe(true);
  await act(async () => fireEvent.keyDown(box(), { key: "Enter", metaKey: true }));
  expect(call).not.toHaveBeenCalled();
});

test("Cancel and Escape put the ticket back as it was", async () => {
  backend({ queue_brief: () => "## Plan\nDo it" });
  await brief();
  fireEvent.click(ticket()!);
  fireEvent.change(box(), { target: { value: "Changed" } });
  fireEvent.click(btn("Cancel"));
  expect(screen.getByText("Do it")).toBeTruthy();
  fireEvent.click(ticket()!);
  expect(box().value).toBe("## Plan\nDo it");
  fireEvent.change(box(), { target: { value: "Changed" } });
  fireEvent.keyDown(box(), { key: "Escape" });
  expect(screen.getByText("Do it")).toBeTruthy();
  expect(screen.queryByRole("textbox", { name: "Ticket" })).toBeNull();
});
