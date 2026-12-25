import { act, fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { item, project, backend, brief } from "./queue.helpers";

const chatButton = () => screen.queryByRole("button", { name: "Chat" });

test("an item shows Chat in every state", async () => {
  const { rerender } = await brief({ item: item({ state: "review" }) });
  expect(chatButton()).toBeTruthy();
  for (const state of ["queued", "hold", "working", "checks", "failed", "stopped", "triaging", "clarify"] as const) {
    await rerender({ item: item({ state }) });
    expect(chatButton()).toBeTruthy();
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
  expect(text).toContain("It has no brief.");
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
