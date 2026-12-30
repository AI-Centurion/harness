import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { button, stub, chat } from "./chat.helpers";
import { SLACK_THREADS } from "../mock/slack";

test("a minimised chat's heading shows the count of unread conversations, and an open one shows none", () => {
  const folded = chat(stub({ unreadConversations: 3, fold: { open: false, toggle: vi.fn(), show: vi.fn() } }));
  const heading = button("Collaborate, 3 unread conversations");
  expect(heading.querySelector(".collab-unread")!.textContent).toBe("3");
  folded.unmount();
  chat(stub({ unreadConversations: 3 }));
  expect(button("Collaborate").querySelector(".collab-unread")).toBeNull();
});

test("a minimised chat shows only its Collaborate heading, with no New chat, and a click opens it again", () => {
  const shared = stub({ fold: { open: false, toggle: vi.fn(), show: vi.fn() } });
  chat(shared);
  expect(screen.queryByRole("button", { name: "New chat" })).toBeNull();
  expect(document.getElementById("chat")!.getAttribute("data-open")).toBe("false");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(true);
  expect(document.querySelector(".resize-handle.bottom")).toBeNull();
  const heading = button("Collaborate");
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(heading);
  expect(shared.fold.toggle).toHaveBeenCalled();
});

test("the chat's height follows its handle and is kept", () => {
  chat(stub());
  const chatBox = document.getElementById("chat")!;
  expect(chatBox.style.height).toBe("");
  const handle = screen.getByRole("separator", { name: "Collaborate height" });
  fireEvent.keyDown(handle, { key: "ArrowUp" });
  expect(chatBox.style.height).toBe("120px");
  fireEvent.keyDown(handle, { key: "ArrowUp" });
  expect(chatBox.style.height).toBe("130px");
  expect(localStorage.getItem("chatHeight")).toBe("120");
});

test("a kept height is used while the chat is open, and not while it is minimised", () => {
  localStorage.setItem("chatHeight", "250");
  chat(stub()).unmount();
  chat(stub());
  expect(document.getElementById("chat")!.style.height).toBe("250px");
});

test("a minimised chat keeps no height", () => {
  localStorage.setItem("chatHeight", "250");
  chat(stub({ fold: { open: false, toggle: vi.fn(), show: vi.fn() } }));
  expect(document.getElementById("chat")!.style.height).toBe("");
});

test("dragging the top edge sets the chat's height, and ending the drag keeps it", () => {
  chat(stub());
  const handle = screen.getByRole("separator", { name: "Collaborate height" });
  Object.assign(handle, { setPointerCapture: vi.fn(), hasPointerCapture: () => true });
  fireEvent.pointerDown(handle, { pointerId: 1 });
  fireEvent.pointerMove(handle, { pointerId: 1, clientY: innerHeight - 300 });
  expect(document.getElementById("chat")!.style.height).toBe("300px");
  fireEvent.lostPointerCapture(handle, { pointerId: 1 });
  expect(localStorage.getItem("chatHeight")).toBe("300");
});

test("a minimised chat's count includes a read Slack conversation whose Claude waits, and an unread one only once", () => {
  const threads = [{ ...SLACK_THREADS[0], id: 3, unread: 0 }, { ...SLACK_THREADS[0], id: 4, unread: 2 }];
  const minimised = (waiting: number[], unreadConversations: number) =>
    chat(stub({ unreadConversations, slack: { ...stub().slack, threads, waiting: new Set(waiting), anyWaiting: true }, fold: { open: false, toggle: vi.fn(), show: vi.fn() } }));
  const readOnly = minimised([3], 0);
  const heading = button("Collaborate, Claude needs you");
  expect(heading.querySelector(".collab-unread")!.textContent).toBe("1");
  expect(heading.querySelector(".chat-tab-dot")).toBeNull();
  readOnly.unmount();
  minimised([3, 4], 1);
  expect(document.querySelector(".collab-unread")!.textContent).toBe("2");
});
