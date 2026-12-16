import { act, fireEvent, renderHook, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { NO_CHATS, useChats } from "../chat";
import { GUEST_ME } from "../mock/shared";
import { QUEUE_LINK } from "../util";
import { backend, calls, button, QUEUE_JUMP, stub, chat, live, tab } from "./chat.helpers";

test("the owner's chat has New chat in its header, a tab for each chat, the open one with its people, its context and an end button, and every message", () => {
  chat(stub());
  expect(within(document.querySelector(".chat-head")!).getByRole("button", { name: "New chat" })).toBeTruthy();
  expect(within(document.querySelector(".chat-tabs")!).queryByRole("button", { name: "New chat" })).toBeNull();
  const tabs = screen.getAllByRole("tab");
  expect(tabs.map((t) => t.textContent)).toEqual(["Queue jump", "Billing launch", "Site copy"]);
  expect(tabs.map((t) => t.getAttribute("aria-selected"))).toEqual(["true", "false", "false"]);
  expect(tabs.every((t) => t.querySelector("svg.icon"))).toBe(true);
  const open = tabs[0].parentElement!;
  expect(open.getAttribute("data-selected")).toBe("true");
  expect([...open.querySelectorAll(".chat-tab-icon")].map((b) => b.getAttribute("aria-label"))).toEqual(["People in Queue jump: 4", "Chat context: Harness", "End Queue jump"]);
  expect([...open.querySelectorAll(".chat-tab-icon")].map((b) => b.textContent)).toEqual(["4", "1", "×"]);
  expect(button("Chat context: Harness").title).toBe("Chat context: Harness");
  expect(tabs[1].parentElement!.querySelector(".chat-tab-icon")).toBeNull();
  expect(document.querySelector(".chat-bar")).toBeNull();
  expect(document.querySelectorAll(".chat-line")).toHaveLength(7);
  expect(screen.getByRole("link", { name: "T103" }).getAttribute("href")).toBe(`${QUEUE_LINK}103`);
  expect(button("Send to Claude in Queue jump with Daniel")).toBeTruthy();
  expect((screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement).placeholder).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(document.querySelector(".resize-handle.bottom")).toBeTruthy();
  expect(document.querySelector(".chat-empty")).toBeNull();
});

test("a tab with unread lines has a red dot naming how many, and one with none has no dot", () => {
  chat(stub({ unreadBy: { 1: 0, 2: 3 } }));
  const [queueJump, billing, site] = screen.getAllByRole("tab");
  expect(queueJump.querySelector(".chat-tab-dot")).toBeNull();
  expect(within(billing).getByRole("img", { name: "3 unread" }).className).toBe("chat-tab-dot");
  expect(site.querySelector(".chat-tab-dot")).toBeNull();
});

test("the open tab's buttons do not pick the tab", () => {
  const shared = stub();
  chat(shared);
  fireEvent.click(button("People in Queue jump: 4"));
  fireEvent.click(button("Chat context: Harness"));
  expect(shared.pick).not.toHaveBeenCalled();
});

test("a tab opens its chat", () => {
  const shared = stub();
  chat(shared);
  fireEvent.click(screen.getByRole("tab", { name: "Billing launch" }));
  expect(shared.pick).toHaveBeenCalledWith(2);
});

const nameField = () => screen.getByRole("textbox", { name: "Chat name" }) as HTMLInputElement;

test("the owner's double click on a tab opens a field with its name; Enter renames the chat and gives the tab back its focus", async () => {
  const shared = stub();
  chat(shared);
  fireEvent.doubleClick(tab("Billing launch"));
  expect(screen.queryByRole("tab", { name: "Billing launch" })).toBeNull();
  expect(nameField().value).toBe("Billing launch");
  expect(document.activeElement).toBe(nameField());
  fireEvent.change(nameField(), { target: { value: "Billing v2" } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await waitFor(() => expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull());
  expect(shared.rename).toHaveBeenCalledWith(2, "Billing v2");
  expect(document.activeElement).toBe(tab("Billing launch"));
});

test("F2 on the owner's tab opens the field, and Escape closes it without renaming", () => {
  const shared = stub();
  chat(shared);
  fireEvent.keyDown(tab("Site copy"), { key: "F2" });
  fireEvent.change(nameField(), { target: { value: "Never saved" } });
  fireEvent.keyDown(nameField(), { key: "Escape" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
  expect(shared.rename).not.toHaveBeenCalled();
  expect(document.activeElement).toBe(tab("Site copy"));
  // Other keys on a tab do nothing.
  fireEvent.keyDown(tab("Site copy"), { key: "Enter" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
});

test("a rename that fails keeps the field open with the error", async () => {
  const shared = stub({ rename: vi.fn(async () => "A chat needs a name.") });
  chat(shared);
  fireEvent.doubleClick(tab("Queue jump"));
  fireEvent.change(nameField(), { target: { value: "  " } });
  fireEvent.keyDown(nameField(), { key: "Enter" });
  await waitFor(() => expect(screen.getByText("A chat needs a name.")).toBeTruthy());
  expect(nameField().getAttribute("aria-invalid")).toBe("true");
  expect(shared.rename).toHaveBeenCalledWith(1, "  ");
});

test("a guest's double click or F2 on a tab does not open the field", () => {
  const shared = stub();
  chat(shared, GUEST_ME);
  fireEvent.doubleClick(tab("Billing launch"));
  fireEvent.keyDown(tab("Billing launch"), { key: "F2" });
  expect(screen.queryByRole("textbox", { name: "Chat name" })).toBeNull();
  expect(shared.rename).not.toHaveBeenCalled();
});

test("renaming a chat calls rename_chat and shows the new name at once; a refusal answers its error and keeps the name", async () => {
  live();
  const { result } = renderHook(() => useChats());
  await waitFor(() => expect(result.current.list.chats).toHaveLength(4));
  let answer: string | null = "";
  await act(async () => void (answer = await result.current.rename(2, " Billing v2 ")));
  expect(answer).toBeNull();
  expect(calls("rename_chat")).toEqual([{ chat: 2, title: " Billing v2 " }]);
  expect(result.current.list.chats.map((c) => c.title)).toEqual(["Queue jump", "Billing v2", "Site copy", "Weekly review"]);
  await act(async () => void (answer = await result.current.rename(2, " ")));
  expect(answer).toBe("A chat needs a name.");
  expect(result.current.list.chats[1].title).toBe("Billing v2");
});

test("a rename answered before the chats are first read changes nothing", async () => {
  backend({ rename_chat: () => QUEUE_JUMP, list_chats: () => new Promise(() => {}) });
  const { result } = renderHook(() => useChats());
  await act(async () => void (await result.current.rename(1, "Queue jump")));
  expect(result.current.list).toBe(NO_CHATS);
});
