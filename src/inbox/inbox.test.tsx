// WhatsApp conversations in Collaborate: their tabs, the list that finds one, and the open conversation with its reply box.
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, calls, chat, stub, tab } from "../chat/chat.helpers";
import { inboxAnswers } from "../mock/inbox";
import { GUEST_ME } from "../mock/shared";

const conversations = inboxAnswers.inbox_conversations();
const [MARIA, OAK_STREET] = conversations;
const inboxState = (over = {}) => ({ conversations, tabs: conversations.filter((c) => c.tab_opened_at !== null), current: null, messages: [], end: vi.fn(async () => {}), mute: vi.fn(async () => {}), open: vi.fn(async () => {}), refresh: vi.fn(), ...over });
const openOnMaria = (over = {}) => stub({ inbox: inboxState({ current: MARIA, messages: inboxAnswers.inbox_messages(), ...over }) });
const press = (name: string) => act(async () => void fireEvent.click(button(name)));

test("each open conversation has a tab, with a dot while it is unread, and a click picks it", () => {
  const shared = stub({ inbox: inboxState() });
  chat(shared);
  expect(screen.queryByRole("tab", { name: /Oak Street/ })).toBeNull();
  const maria = screen.getByRole("tab", { name: /^Maria Smith/ });
  expect(maria.querySelector(".chat-tab-dot")).not.toBeNull();
  expect(tab("Tom Baker").querySelector(".chat-tab-dot")).toBeNull();
  fireEvent.click(maria);
  expect(shared.pickInbox).toHaveBeenCalledWith(MARIA.id);
});

test("the WhatsApp button lists every conversation; a search narrows it, and picking one opens it and closes the list", async () => {
  const shared = stub({ inbox: inboxState() });
  chat(shared);
  fireEvent.click(button("WhatsApp"));
  const list = screen.getByRole("list", { name: "Conversations" });
  expect(list.children).toHaveLength(conversations.length);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search names" }), { target: { value: "oak" } });
  expect(list.children).toHaveLength(1);
  await act(async () => void fireEvent.click(list.querySelector("button")!));
  expect(shared.openInbox).toHaveBeenCalledWith(OAK_STREET.id);
  expect(screen.queryByRole("list", { name: "Conversations" })).toBeNull();
});

test("a guest gets no WhatsApp button", () => {
  chat(stub({ inbox: inboxState() }), GUEST_ME);
  expect(screen.queryByRole("button", { name: "WhatsApp" })).toBeNull();
});

test("the picked conversation shows its messages in place of the chat's, and can be muted and ended", async () => {
  const shared = openOnMaria();
  chat(shared);
  expect(screen.getByText("Yes, he agreed to the longer notice period.").closest(".inbox-message")!.className).toContain("from-me");
  expect(screen.getByText(/Smith lease v3\.pdf/)).toBeTruthy();
  expect(document.querySelector(".chat-messages")).toBeNull();
  await press("Mute");
  expect(shared.inbox.mute).toHaveBeenCalledWith(MARIA.id);
  await press("End Maria Smith");
  expect(shared.inbox.end).toHaveBeenCalledWith(MARIA.id);
});

test("Claude's draft fills the reply box and can be undone; only Send sends", async () => {
  backend(inboxAnswers);
  const shared = openOnMaria();
  chat(shared);
  const reply = screen.getByRole("textbox", { name: "Reply" }) as HTMLTextAreaElement;
  fireEvent.change(reply, { target: { value: "this afternoon" } });
  await press("Draft with Claude");
  expect(calls("draft_inbox_reply")).toEqual([{ conversation: MARIA.id, guidance: "this afternoon" }]);
  expect(reply.value).toBe(inboxAnswers.draft_inbox_reply());
  await press("Undo draft");
  expect(reply.value).toBe("this afternoon");
  expect(calls("send_inbox_message")).toEqual([]);
  await press("Send");
  expect(calls("send_inbox_message")).toEqual([{ conversation: MARIA.id, text: "this afternoon" }]);
  await waitFor(() => expect(reply.value).toBe(""));
  expect(shared.inbox.refresh).toHaveBeenCalled();
});

test("a reply that could not be sent stays in the box, with the error shown", async () => {
  backend({ ...inboxAnswers, send_inbox_message: () => Promise.reject("WhatsApp is disconnected") });
  chat(openOnMaria());
  const reply = screen.getByRole("textbox", { name: "Reply" }) as HTMLTextAreaElement;
  fireEvent.change(reply, { target: { value: "Hello" } });
  await press("Send");
  expect(screen.getByText("WhatsApp is disconnected")).toBeTruthy();
  expect(reply.value).toBe("Hello");
});
