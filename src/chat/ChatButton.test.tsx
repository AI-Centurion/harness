import { fireEvent, render } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { ChatButton, chatShownIn, rememberChatShown, type ChatInfo } from "../chat";
import { collaborateLabel } from "./ChatButton";
import { button } from "./chat.helpers";

test("the chat button shows the orange count of unread conversations, and none at zero", () => {
  const onOpen = vi.fn();
  const { rerender } = render(<ChatButton unread={2} open={false} onOpen={onOpen} />);
  fireEvent.click(button("Collaborate, 2 unread conversations"));
  expect(onOpen).toHaveBeenCalled();
  expect(document.querySelector(".collab-unread")!.textContent).toBe("2");
  rerender(<ChatButton unread={1} open={false} onOpen={onOpen} />);
  expect(button("Collaborate, 1 unread conversation")).toBeTruthy();
  rerender(<ChatButton unread={0} open onOpen={onOpen} />);
  expect(button("Collaborate").getAttribute("aria-expanded")).toBe("true");
  expect(document.querySelector(".collab-unread")).toBeNull();
});

test("what a chat showed is kept per chat, the records of chats gone are dropped, and a broken record reads as none", () => {
  localStorage.clear();
  const chats = [{ id: 1 }, { id: 2 }] as ChatInfo[];
  expect(chatShownIn(1)).toBeNull();
  rememberChatShown(1, { project: "p1", view: null, brief: 8, showBrief: true }, chats);
  rememberChatShown(2, { project: "p2", view: { session: "project", metrics: true }, brief: null, showBrief: false }, chats);
  expect(chatShownIn(1)).toEqual({ project: "p1", view: null, brief: 8, showBrief: true });
  expect(chatShownIn(2)?.view).toEqual({ session: "project", metrics: true });
  rememberChatShown(2, { project: "p3", view: null, brief: null, showBrief: false }, [chats[1]]);
  expect(chatShownIn(1)).toBeNull();
  expect(chatShownIn(2)?.project).toBe("p3");
  localStorage.setItem("chatShown", JSON.stringify({ 1: { project: 5 } }));
  expect(chatShownIn(1)).toBeNull();
  localStorage.setItem("chatShown", "null");
  expect(chatShownIn(1)).toBeNull();
  localStorage.setItem("chatShown", "{");
  expect(chatShownIn(1)).toBeNull();
  const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  expect(() => rememberChatShown(1, { project: "p1", view: null, brief: null, showBrief: false }, chats)).not.toThrow();
  setItem.mockRestore();
  localStorage.clear();
});

test("the Collaborate label names the unread conversations and a waiting Claude", () => {
  expect(collaborateLabel(0)).toBe("Collaborate");
  expect(collaborateLabel(0, true)).toBe("Collaborate, Claude needs you");
  expect(collaborateLabel(2, true)).toBe("Collaborate, 2 unread conversations, Claude needs you");
});
