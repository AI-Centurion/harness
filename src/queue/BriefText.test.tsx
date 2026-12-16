import { act, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, backend, calls, later, h3s, brief } from "./queue.helpers";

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
