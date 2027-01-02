// WhatsApp conversations in Collaborate: their tabs, the list that finds one, and the open conversation with its reply box.
import { act, fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, calls, chat, inboxState, NO_CLAUDE_NEWS, stub, tab } from "../chat/chat.helpers";
import { openTab } from "../app/openTab";
import { inboxAnswers, inboxAnswersWith } from "../mock/inbox";
import { GUEST_ME } from "../mock/shared";
import { ConversationView } from "./ConversationView";
import { type Conversation, type Message } from "./types";
import { useInbox } from "./useInbox";

const conversations = inboxAnswers.inbox_conversations();
const [MARIA, OAK_STREET] = conversations;
const withTabs = (over: Parameters<typeof inboxState>[0] = {}) => inboxState({ conversations, tabs: conversations.filter((c) => c.tab_opened_at !== null), ...over });
// Collaborate with Maria's conversation picked. `maria`: how her conversation differs from the mock's.
const openOnMaria = (maria: Partial<Conversation> = {}, messages = inboxAnswers.inbox_messages()) => {
  const current = { ...MARIA, ...maria };
  return stub({ inbox: withTabs({ current, tabs: [current], messages }) });
};
const press = (name: string) => act(async () => void fireEvent.click(button(name)));

test("each open conversation has a tab, with a dot while it is unread, and a click picks it", () => {
  const shared = stub({ inbox: withTabs() });
  chat(shared);
  expect(screen.queryByRole("tab", { name: /Oak Street/ })).toBeNull();
  const maria = screen.getByRole("tab", { name: /^Maria Smith/ });
  expect(maria.querySelector(".chat-tab-dot")).not.toBeNull();
  expect(tab("Tom Baker").querySelector(".chat-tab-dot")).toBeNull();
  fireEvent.click(maria);
  expect(shared.pickInbox).toHaveBeenCalledWith(MARIA.id);
});

test("the Messages button lists every conversation; a search narrows it, and picking one opens it and closes the list", async () => {
  const shared = stub({ inbox: withTabs() });
  chat(shared);
  fireEvent.click(button("Messages"));
  const list = screen.getByRole("list", { name: "Conversations" });
  expect(list.children).toHaveLength(conversations.length);
  fireEvent.change(screen.getByRole("searchbox", { name: "Search names" }), { target: { value: "oak" } });
  expect(list.children).toHaveLength(1);
  await act(async () => void fireEvent.click(list.querySelector("button")!));
  expect(shared.openInbox).toHaveBeenCalledWith(OAK_STREET.id);
  expect(screen.queryByRole("list", { name: "Conversations" })).toBeNull();
});

test("a guest gets no Messages button", () => {
  chat(stub({ inbox: withTabs() }), GUEST_ME);
  expect(screen.queryByRole("button", { name: "Messages" })).toBeNull();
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

test("only Send sends the reply, and empties the box", async () => {
  backend(inboxAnswers);
  const shared = openOnMaria();
  chat(shared);
  const reply = screen.getByRole("textbox", { name: "Reply" }) as HTMLTextAreaElement;
  fireEvent.change(reply, { target: { value: "this afternoon" } });
  expect(calls("send_inbox_message")).toEqual([]);
  await press("Send");
  expect(calls("send_inbox_message")).toEqual([{ conversation: MARIA.id, text: "this afternoon" }]);
  await waitFor(() => expect(reply.value).toBe(""));
  expect(shared.inbox.refresh).toHaveBeenCalled();
});

test("Enter sends a chat reply, and ⇧Enter starts a new line", async () => {
  backend(inboxAnswers);
  chat(openOnMaria());
  const reply = screen.getByRole("textbox", { name: "Reply" });
  fireEvent.change(reply, { target: { value: "on my way" } });
  await act(async () => void fireEvent.keyDown(reply, { key: "Enter", shiftKey: true }));
  expect(calls("send_inbox_message")).toEqual([]);
  await act(async () => void fireEvent.keyDown(reply, { key: "Enter" }));
  expect(calls("send_inbox_message")).toEqual([{ conversation: MARIA.id, text: "on my way" }]);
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

test("Bring in Claude starts it on a conversation whose projects are picked", async () => {
  const shared = openOnMaria({ projects: ["api"] });
  chat(shared);
  expect(button("Chat context: Billing API")).toBeTruthy();
  await press("Bring in Claude");
  expect(shared.inbox.bringIn).toHaveBeenCalledWith(MARIA.id);
});

test("with no project picked, Bring in Claude asks for them, then saves them and starts it", async () => {
  const shared = openOnMaria();
  chat(shared);
  await press("Bring in Claude");
  expect(shared.inbox.bringIn).not.toHaveBeenCalled();
  const dialog = screen.getByRole("dialog", { name: "Projects in Maria Smith" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Site" }));
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Bring in Claude" })));
  expect(shared.inbox.setProjects).toHaveBeenCalledWith(MARIA.id, ["site"]);
  expect(shared.inbox.bringIn).toHaveBeenCalledWith(MARIA.id);
});

test("the projects button changes the projects without bringing Claude in", async () => {
  const shared = openOnMaria();
  chat(shared);
  await press("Chat context: no projects");
  const dialog = screen.getByRole("dialog", { name: "Projects in Maria Smith" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Site" }));
  await act(async () => void fireEvent.click(within(dialog).getByRole("button", { name: "Save" })));
  expect(shared.inbox.setProjects).toHaveBeenCalledWith(MARIA.id, ["site"]);
  expect(shared.inbox.bringIn).not.toHaveBeenCalled();
});

test("with Claude in, a line sits above the first message it has not seen, and Update gives it those", async () => {
  const messages = inboxAnswers.inbox_messages().map((m, i) => ({ ...m, seen_by_claude: i < 3 }));
  const shared = openOnMaria({ projects: ["api"], agent_item: 117 }, messages);
  chat(shared);
  expect(screen.getByText("claude unseen from this point").nextElementSibling!.textContent).toContain("Smith lease v3.pdf");
  await press("Update with unseen messages (2)");
  expect(shared.inbox.update).toHaveBeenCalledWith(MARIA.id);
});

test("a tab whose Claude waits for the user has a red dot", () => {
  const waiting = new Set([MARIA.id]);
  chat(stub({ inbox: withTabs({ news: { ...NO_CLAUDE_NEWS, asking: waiting, waiting, anyWaiting: true } }) }));
  expect(screen.getByRole("img", { name: "2 unread, Claude is waiting for you" }).className).toContain("claude-needs-you");
});

test("the queue and main pane keep to the conversation's projects, or to none while none is picked", () => {
  const withProjects = openOnMaria({ projects: ["api"], agent_item: 117 });
  expect(openTab(withProjects, false)).toMatchObject({ key: `inbox:${MARIA.id}`, projects: ["api"], claudeItem: 117 });
  expect(openTab(openOnMaria(), false)).toBeNull();
});

test("picking projects and bringing Claude in ask the Mac, then read the conversation again", async () => {
  backend(inboxAnswersWith(true));
  const { result } = renderHook(() => useInbox(true, false, MARIA.id, true, [], vi.fn()));
  await waitFor(() => expect(result.current.current?.id).toBe(MARIA.id));
  await act(async () => void (await result.current.setProjects(MARIA.id, ["api"])));
  await act(() => result.current.bringIn(MARIA.id));
  await waitFor(() => expect(result.current.current).toMatchObject({ projects: ["api"], agent_item: 117 }));
  await act(async () => void (await result.current.update(MARIA.id)));
  expect(calls("update_inbox_claude")).toEqual([{ conversation: MARIA.id }]);
});

test("a double-click on a person's tab names them in Google Contacts, and shows why it could not", async () => {
  const nameContact = vi.fn(async (): Promise<string | null> => "Google is not connected.");
  const shared = stub({ inbox: withTabs({ nameContact }) });
  chat(shared);
  fireEvent.doubleClick(screen.getByRole("tab", { name: /^Maria Smith/ }));
  const field = screen.getByRole("textbox", { name: "Name of +44 7700 900111 in Google Contacts" });
  fireEvent.change(field, { target: { value: "Maria Jones" } });
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(nameContact).toHaveBeenCalledWith(MARIA.id, "Maria Jones");
  expect(screen.getByText("Google is not connected.")).toBeTruthy();
});

test("a name Google Contacts took closes the field", async () => {
  const shared = stub({ inbox: withTabs() });
  chat(shared);
  fireEvent.doubleClick(screen.getByRole("tab", { name: /^Maria Smith/ }));
  const field = screen.getByRole("textbox", { name: "Name of +44 7700 900111 in Google Contacts" });
  fireEvent.change(field, { target: { value: "Maria Jones" } });
  await act(async () => void fireEvent.keyDown(field, { key: "Enter" }));
  expect(shared.inbox.nameContact).toHaveBeenCalledWith(MARIA.id, "Maria Jones");
  expect(screen.queryByRole("textbox", { name: /in Google Contacts/ })).toBeNull();
});

test("a tab whose number Harness does not know cannot be renamed", () => {
  chat(stub({ inbox: withTabs() }));
  fireEvent.keyDown(tab("Tom Baker"), { key: "F2" });
  fireEvent.doubleClick(tab("Tom Baker"));
  expect(screen.queryByRole("textbox", { name: /in Google Contacts/ })).toBeNull();
  fireEvent.keyDown(screen.getByRole("tab", { name: /^Maria Smith/ }), { key: "F2" });
  expect(screen.getByRole("textbox", { name: /in Google Contacts/ })).toBeTruthy();
});

test("a photo shows once the phone has downloaded it, in place of the text that stood for it", async () => {
  backend({ ...inboxAnswers, inbox_attachment: () => "data:image/jpeg;base64,AA==" });
  const text: Message = { ...inboxAnswers.inbox_messages()[0], id: 901, kind: "text", text: "Downloading message...", media_version: "1" };
  const photo: Message = { ...text, kind: "image", text: "", file_name: "IMG_0135.heic", mime: "image/heic", media_version: "2" };
  const conversationWith = (message: Message) => <ConversationView conversation={MARIA} messages={[message]} busy={false} onMute={vi.fn()} onSent={vi.fn()} onBringIn={vi.fn()} onUpdate={vi.fn()} />;
  const { rerender } = render(conversationWith(text));
  expect(screen.queryByRole("img", { name: "Photo" })).toBeNull();
  rerender(conversationWith(photo));
  expect((await screen.findByRole("img", { name: "Photo" })).getAttribute("src")).toBe("data:image/jpeg;base64,AA==");
  expect(calls("inbox_attachment")).toEqual([{ message: 901 }]);
});

test("Cancel closes the list of conversations without opening one", () => {
  const shared = stub({ inbox: withTabs() });
  chat(shared);
  fireEvent.click(button("Messages"));
  fireEvent.click(button("Cancel"));
  expect(screen.queryByRole("list", { name: "Conversations" })).toBeNull();
  expect(shared.openInbox).not.toHaveBeenCalled();
});

test("a new message scrolls into view only while the newest one was", () => {
  const all = inboxAnswers.inbox_messages();
  const conversationWith = (messages: Message[]) => <ConversationView conversation={MARIA} messages={messages} busy={false} onMute={vi.fn()} onSent={vi.fn()} onBringIn={vi.fn()} onUpdate={vi.fn()} />;
  const { container, rerender } = render(conversationWith(all.slice(0, 2)));
  const log = container.querySelector(".inbox-log")!;
  Object.defineProperties(log, { scrollHeight: { value: 1000 }, clientHeight: { value: 200 } });
  fireEvent.scroll(log, { target: { scrollTop: 100 } });
  rerender(conversationWith(all.slice(0, 3)));
  expect(log.scrollTop).toBe(100);
  fireEvent.scroll(log, { target: { scrollTop: 790 } });
  rerender(conversationWith(all));
  expect(log.scrollTop).toBe(1000);
});
