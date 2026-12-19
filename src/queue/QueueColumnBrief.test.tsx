import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { BriefView } from "../queue";
import type { QueueItem } from "../util";
import { item, chat, settle, btn } from "./QueueColumn.helpers";

test("an item waiting on its checks is marked done or failed, or sent back to the queue", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "" : undefined));
  const call = vi.fn(async () => true);
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 31, state })} error={null} personas={null} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("checks"));
  await settle();
  for (const [name, to] of [["Mark done", "done"], ["Mark failed", "failed"], ["Back to queue", "queued"]]) {
    fireEvent.click(btn(name));
    expect(call).toHaveBeenLastCalledWith("leave_checks", { id: 31, to });
  }
  rerender(brief("working"));
  for (const name of ["Mark done", "Mark failed", "Back to queue"]) expect(screen.queryByRole("button", { name })).toBeNull();
});

test("Request changes on a queued item holds it, and the note goes to the triager or the item goes back", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "A brief" : undefined));
  let done: (ok: boolean) => void = () => {};
  const call = vi.fn(async (cmd: string) => (cmd === "revise_queue_item" ? new Promise<boolean>((r) => (done = r)) : true));
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 34, state })} error={null} personas={null} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("queued"));
  await settle();
  fireEvent.click(btn("Request changes"));
  expect(call).toHaveBeenLastCalledWith("hold_queue_item", { id: 34 });
  rerender(brief("hold"));
  await settle();
  expect(screen.queryByRole("button", { name: "Request changes" })).toBeNull();
  expect((btn("Send to triage") as HTMLButtonElement).disabled).toBe(true);
  const box = screen.getByLabelText("What should change?") as HTMLTextAreaElement;
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).not.toHaveBeenCalledWith("revise_queue_item", expect.anything());
  fireEvent.change(box, { target: { value: "  Use the other file  " } });
  // A note the back end refuses stays in the box.
  fireEvent.keyDown(box, { key: "Enter", metaKey: true });
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 34, note: "Use the other file" });
  await act(async () => done(false));
  expect(box.value).toBe("  Use the other file  ");
  fireEvent.click(btn("Send to triage"));
  expect(call).toHaveBeenLastCalledWith("revise_queue_item", { id: 34, note: "Use the other file" });
  expect((btn("Sending…") as HTMLButtonElement).disabled).toBe(true);
  expect((btn("Cancel") as HTMLButtonElement).disabled).toBe(true);
  await act(async () => done(true));
  expect(box.value).toBe("");
  fireEvent.click(btn("Cancel"));
  expect(call).toHaveBeenLastCalledWith("unhold_queue_item", { id: 34 });
});

test("while an agent runs the brief shows the full brief and no working strip", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "A brief" : undefined));
  const brief = (state: QueueItem["state"]) => (
    <BriefView item={item({ id: 32, state, step: "Reading", text: "Do the thing" })} error={null} personas={null} projects={[]} call={vi.fn(async () => true)} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief("triaging"));
  await settle();
  expect(screen.queryByText("Agent is working")).toBeNull();
  expect(screen.getByRole("heading", { name: "Ticket" })).toBeTruthy();
  expect(screen.getByText("A brief")).toBeTruthy();
  rerender(brief("queued"));
  await settle();
  expect(screen.getByRole("button", { name: "Archive" })).toBeTruthy();
  expect(screen.getByRole("button", { name: "Delete" })).toBeTruthy();
  expect(screen.queryByText("Agent is working")).toBeNull();
});

test("a clarify item's brief shows neither the questions nor a button to talk: its conversation asks them", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "" : undefined));
  const questions = [{ question: "Which list?", header: "List", options: [{ label: "Archive", description: "" }, { label: "Queue", description: "" }], multiSelect: false }];
  const brief = (over: Partial<QueueItem>) => (
    <BriefView item={item({ id: 33, state: "clarify", ...over })} error={null} personas={null} projects={[]} call={vi.fn(async () => true)} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief({ clarify: questions }));
  await settle();
  expect(screen.getByRole("heading", { name: "Questions for you" })).toBeTruthy();
  expect(screen.queryByText("Which list?")).toBeNull();
  expect(screen.getByText(/Starting the conversation…/)).toBeTruthy();
  expect(screen.queryByText(/Select the item in Clarify/)).toBeNull();
  expect(screen.queryByRole("button", { name: /Submit|Talk/ })).toBeNull();
  rerender(brief({ clarify: [], worker_report: "brief wrong\nWrong file." }));
  await settle();
  expect(screen.getByRole("heading", { name: "The ticket was wrong" })).toBeTruthy();
  expect(screen.getByText(/Starting the conversation…/)).toBeTruthy();
  expect(screen.queryByRole("button", { name: /Talk/ })).toBeNull();
});

test("the flame left of the title turns automerge on and off", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => (cmd === "queue_history" ? [] : cmd === "queue_brief" ? "" : undefined));
  const call = vi.fn(async () => true);
  const brief = (automerge: boolean) => (
    <BriefView item={item({ id: 35, state: "queued", automerge })} error={null} personas={null} projects={[]} call={call} running={undefined} chat={chat} onDelete={vi.fn()} onArchive={vi.fn()} onMoved={vi.fn()} onPr={vi.fn()} />
  );
  const { rerender } = render(brief(false));
  await settle();
  const flame = btn("Automerge");
  expect(flame.getAttribute("aria-pressed")).toBe("false");
  expect(flame.title).toBe("This will merge when all checks pass and the agent has finished.");
  expect(flame.nextElementSibling!.tagName).toBe("H2");
  fireEvent.click(flame);
  expect(call).toHaveBeenLastCalledWith("set_automerge", { id: 35, on: true });
  rerender(brief(true));
  fireEvent.click(btn("Automerge"));
  expect(call).toHaveBeenLastCalledWith("set_automerge", { id: 35, on: false });
});
