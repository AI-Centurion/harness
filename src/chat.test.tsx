// The shared chat (chat.tsx): its helpers, its polling, the desktop and phone views for the owner and for a guest,
// and every call it makes, with Tauri's back end mocked.
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ReactNode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  CHAT_POLL_MS,
  CONVERSATION_LINK_EVENT,
  ChatButton,
  ChatDrawer,
  ChatSidebarButton,
  NO_CHAT,
  SharedChat,
  ShownLogContext,
  chatPeople,
  chatShown,
  hhmm,
  openConversation,
  placeholder,
  tone,
  useChat,
  useChatUnread,
  usePhone,
  useSharedChat,
  useShowLog,
  useShownLog,
  withQueueLinks,
  type Chat,
  type ChatLeave,
  type ShownLog,
} from "./chat";
import { CHAT, GUEST_ME, OWNER_ME } from "./mock/shared";
import { MeContext, type Whoami } from "./sharing";
import { phoneLayout, QUEUE_LINK } from "./util";

type Handler = (args: any) => unknown;
function backend(handlers: Record<string, Handler> = {}) {
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => handlers[cmd]?.(args)) as typeof invoke);
}
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const button = (name: string | RegExp) => screen.getByRole("button", { name }) as HTMLButtonElement;

const INVITES = [
  { login: "daniel@adeptmind.ai", name: "Daniel", added_at: "2026-12-01 09:00:00" },
  { login: "priya@adeptmind.ai", name: "Priya", added_at: "2026-12-01 09:00:00" },
];
const FULL: Chat = { ...CHAT, invites: INVITES };
const SHOWN: ShownLog = { sessionId: "sid-x", transcript: "tx", name: "Queue jump with Daniel", pane: "%3" };

beforeEach(() => {
  backend();
  localStorage.clear();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});
afterEach(() => vi.useRealTimers());

function view(ui: ReactNode, me: Whoami = OWNER_ME, shown: ShownLog | null = SHOWN) {
  return render(
    <MeContext.Provider value={me}>
      <ShownLogContext.Provider value={[shown, () => {}]}>{ui}</ShownLogContext.Provider>
    </MeContext.Provider>,
  );
}

test("the owner sees the chat unless sharing is switched off; a guest always does", () => {
  expect(chatShown(OWNER_ME, NO_CHAT)).toBe(false);
  expect(chatShown(OWNER_ME, FULL)).toBe(true);
  expect(chatShown(GUEST_ME, NO_CHAT)).toBe(true);
  expect(chatShown(OWNER_ME, { ...NO_CHAT, sharing: true })).toBe(true);
});

test("each author has a tone: the owner's, Claude's, one of four for the people invited, or a plain one", () => {
  const five = [...INVITES, ...["c", "d", "e"].map((l) => ({ login: l, name: l, added_at: "" }))];
  expect(tone("owner", five)).toBe("owner");
  expect(tone("claude", five)).toBe("claude");
  expect(five.map((i) => tone(i.login, five))).toEqual(["guest-0", "guest-1", "guest-2", "guest-3", "guest-0"]);
  expect(tone("gone@x.com", five)).toBe("guest");
});

test("the people are the host, then the people invited, with notes for the reader", () => {
  expect(chatPeople(OWNER_ME, INVITES).map((p) => `${p.name} ${p.note} ${p.tone}`)).toEqual(["Will you owner", "Daniel read access guest-0", "Priya read access guest-1"]);
  expect(chatPeople(GUEST_ME, INVITES).map((p) => `${p.name} ${p.note}`)).toEqual(["Will host", "Daniel you · read access", "Priya read access"]);
});

test("the host is named from whoami, else the owner's own name, else Owner", () => {
  expect(chatPeople({ ...GUEST_ME, owner: "" }, [])[0].name).toBe("Owner");
  expect(chatPeople({ ...OWNER_ME, owner: "" }, [])[0].name).toBe("Will");
  expect(chatPeople({ ...OWNER_ME, owner: "", name: "" }, [])[0].name).toBe("Owner");
});

test("the placeholder names everyone else in the chat", () => {
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, INVITES))).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, [...INVITES, { login: "s", name: "Sam", added_at: "" }]))).toBe("Message Daniel, Priya and Sam · @Claude to ask Claude");
  expect(placeholder(GUEST_ME, chatPeople(GUEST_ME, INVITES.slice(0, 1)))).toBe("Message Will · @Claude to ask Claude");
  expect(placeholder(OWNER_ME, chatPeople(OWNER_ME, []))).toBe("Message the chat · @Claude to ask Claude");
});

test("times show as hours and minutes, and nothing for a bad one", () => {
  expect(hhmm("2026-12-01T09:05:00Z")).toBe(new Date("2026-12-01T09:05:00Z").toTimeString().slice(0, 5));
  expect(hhmm("not a time")).toBe("");
});

test("item numbers become links, except in code and inside other words or links", () => {
  expect(withQueueLinks("see T103 and T7.")).toBe(`see [T103](${QUEUE_LINK}103) and [T7](${QUEUE_LINK}7).`);
  expect(withQueueLinks("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107")).toBe("`T103` and\n```\nT104\n```\nAT105 [T106](x) /T107");
});

test("the chat is read at once, every 3 seconds, and again on reload; a failed read keeps the last", async () => {
  vi.useFakeTimers();
  let answer: () => Chat = () => FULL;
  backend({ chat_messages: () => answer() });
  const { result, unmount } = renderHook(() => useChat());
  expect(result.current.chat).toBe(NO_CHAT);
  await act(async () => {});
  expect(result.current.chat).toEqual(FULL);
  answer = () => {
    throw "offline";
  };
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS));
  expect(calls("chat_messages")).toHaveLength(2);
  expect(result.current.chat).toEqual(FULL);
  answer = () => NO_CHAT;
  await act(async () => result.current.reload());
  expect(calls("chat_messages")).toHaveLength(3);
  expect(result.current.chat).toEqual(NO_CHAT);
  unmount();
  await act(async () => void vi.advanceTimersByTime(CHAT_POLL_MS * 2));
  expect(calls("chat_messages")).toHaveLength(3);
});

test("a read that answers after the chat is gone changes nothing", async () => {
  let answer!: (c: Chat) => void;
  backend({ chat_messages: () => new Promise<Chat>((r) => (answer = r)) });
  const { result, unmount } = renderHook(() => useChat());
  unmount();
  await act(async () => answer(FULL));
  expect(result.current.chat).toBe(NO_CHAT);
});

test("a shown log is told to the chat until it is not shown", () => {
  const set = vi.fn();
  const wrapper = ({ children }: { children: ReactNode }) => <ShownLogContext.Provider value={[null, set]}>{children}</ShownLogContext.Provider>;
  const { rerender, unmount } = renderHook(({ log }: { log: ShownLog | null }) => useShowLog(log), { wrapper, initialProps: { log: SHOWN as ShownLog | null } });
  expect(set).toHaveBeenLastCalledWith(SHOWN);
  rerender({ log: { ...SHOWN } });
  expect(set).toHaveBeenCalledTimes(1);
  rerender({ log: null });
  expect(set).toHaveBeenLastCalledWith(null);
  expect(set).toHaveBeenCalledTimes(2);
  unmount();
  expect(set).toHaveBeenCalledTimes(2);
});

test("with no provider there is no shown log and showing one does nothing", () => {
  expect(renderHook(() => useShownLog()).result.current).toBeNull();
  expect(() => renderHook(() => useShowLog(SHOWN)).unmount()).not.toThrow();
});

test("opening a conversation sends its session to the app", () => {
  const heard = vi.fn();
  addEventListener(CONVERSATION_LINK_EVENT, (e) => heard((e as CustomEvent).detail), { once: true });
  openConversation("sid-1");
  expect(heard).toHaveBeenCalledWith("sid-1");
});

test("unread counts others' messages since the chat was last open, and opening it marks them seen", () => {
  const { result, rerender } = renderHook(({ chat, open }: { chat: Chat; open: boolean }) => useChatUnread(chat, GUEST_ME, open), { initialProps: { chat: FULL, open: false } });
  expect(result.current).toBe(4);
  rerender({ chat: FULL, open: true });
  expect(result.current).toBe(0);
  expect(localStorage.getItem("chatSeen")).toBe("5");
  rerender({ chat: { ...FULL, messages: [...FULL.messages, { ...FULL.messages[4], id: 6 }] }, open: false });
  expect(result.current).toBe(1);
  expect(renderHook(() => useChatUnread(NO_CHAT, GUEST_ME, true)).result.current).toBe(0);
  expect(localStorage.getItem("chatSeen")).toBe("5");
});

test("the chat button shows the unread count, and none at zero", () => {
  const onOpen = vi.fn();
  const { rerender } = render(<ChatButton unread={2} open={false} onOpen={onOpen} />);
  fireEvent.click(button("Chat, 2 unread"));
  expect(onOpen).toHaveBeenCalled();
  expect(document.querySelector(".chat-unread")!.textContent).toBe("2");
  rerender(<ChatButton unread={0} open onOpen={onOpen} />);
  expect(button("Chat").getAttribute("aria-expanded")).toBe("true");
  expect(document.querySelector(".chat-unread")).toBeNull();
});

test("the owner's chat has the chips, Invite, the delivery, Claude's holding and every message", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  const chips = [...document.querySelectorAll(".chat-chip")].map((c) => c.textContent);
  expect(chips).toEqual(["Will you", "Daniel read access", "Priya read access", "Claude reads what you deliver"]);
  expect(button("Invite")).toBeTruthy();
  expect(button("Deliver pane contents to Claude").disabled).toBe(false);
  expect(screen.getByText("Claude has:")).toBeTruthy();
  expect(document.querySelector(".chat-holding")!.textContent).toBe(`dark-mode-toggle to ${hhmm(CHAT.holdings[0].last_time)}×`);
  expect(document.querySelector(".chat-delivery")!.textContent).toBe(`Will delivered dark-mode-toggle to Claude · ${hhmm(CHAT.messages[0].at)}`);
  expect(screen.getByRole("link", { name: "T103" }).getAttribute("href")).toBe(`${QUEUE_LINK}103`);
  expect(button("Send to Claude in Queue jump with Daniel")).toBeTruthy();
  expect((screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement).placeholder).toBe("Message Daniel and Priya · @Claude to ask Claude");
  expect(document.querySelector(".resize-handle.bottom")).toBeTruthy();
});

test("a guest's chat names the host, has no Invite, and says the owner can send Claude's answer", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />, GUEST_ME);
  expect(document.querySelector(".chat-chip")!.textContent).toBe("Will host");
  expect(screen.queryByRole("button", { name: "Invite" })).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
  expect(screen.getByText("Will can send this to Claude")).toBeTruthy();
});

test("with nothing shown, Deliver is off and Claude's answer has nothing to be sent to", () => {
  view(<SharedChat chat={{ ...FULL, holdings: [] }} reload={() => {}} />, OWNER_ME, null);
  expect(button("Deliver pane contents to Claude").disabled).toBe(true);
  expect(screen.queryByText("Claude has:")).toBeNull();
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});

test("a conversation with no pane cannot be sent to", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />, OWNER_ME, { ...SHOWN, pane: null });
  expect(screen.queryByRole("button", { name: /^Send to Claude/ })).toBeNull();
});

test("Deliver, withdraw and Send to Claude call the back end and reload", async () => {
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  fireEvent.click(button("Deliver pane contents to Claude"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(1));
  expect(calls("deliver_to_claude")).toEqual([{ sessionId: "sid-x", transcript: "tx", conversation: "Queue jump with Daniel" }]);
  fireEvent.click(button("Withdraw dark-mode-toggle from Claude"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(2));
  expect(calls("withdraw_delivery")).toEqual([{ sessionId: "sid-dark-mode-toggle", transcript: "sid-dark-mode-toggle" }]);
  fireEvent.click(button("Send to Claude in Queue jump with Daniel"));
  await waitFor(() => expect(reload).toHaveBeenCalledTimes(3));
  expect(calls("send_chat_to_claude")).toEqual([{ id: 3, pane: "%3" }]);
});

test("a message is posted and the box emptied; one that fails stays, with the error, until the next works", async () => {
  const reload = vi.fn();
  let fails = true;
  backend({
    post_chat: () => {
      if (fails) throw "The chat is closed.";
    },
  });
  view(<SharedChat chat={FULL} reload={reload} />);
  const input = screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;
  expect(button("Send").disabled).toBe(true);
  fireEvent.change(input, { target: { value: "hi" } });
  fireEvent.click(button("Send"));
  await screen.findByRole("alert");
  expect(screen.getByRole("alert").textContent).toBe("The chat is closed.");
  expect(input.value).toBe("hi");
  expect(reload).not.toHaveBeenCalled();
  fails = false;
  fireEvent.click(button("Send"));
  await waitFor(() => expect(input.value).toBe(""));
  expect(calls("post_chat")).toEqual([{ text: "hi" }, { text: "hi" }]);
  expect(screen.queryByRole("alert")).toBeNull();
  expect(reload).toHaveBeenCalledTimes(1);
});

test("Invite opens the Invite dialog, and closing it reloads the chat", async () => {
  backend({ tailnet_people: () => [] });
  const reload = vi.fn();
  view(<SharedChat chat={FULL} reload={reload} />);
  fireEvent.click(button("Invite"));
  const dialog = document.querySelector("dialog.invite") as HTMLDialogElement;
  expect(dialog).toBeTruthy();
  act(() => dialog.close());
  expect(reload).toHaveBeenCalled();
  expect(document.querySelector("dialog.invite")).toBeNull();
});

test("withdrawn lines, and lines whose conversation is gone, read as such", () => {
  const withdrawn = { ...CHAT.messages[0], id: 9, kind: "withdrawn" as const };
  const gone = { ...CHAT.messages[0], id: 10, delivery: null };
  view(<SharedChat chat={{ ...FULL, messages: [withdrawn, gone] }} reload={() => {}} />);
  const lines = [...document.querySelectorAll(".chat-delivery")].map((l) => l.textContent);
  expect(lines[0]).toMatch(/^Will withdrew dark-mode-toggle from Claude · /);
  expect(lines[1]).toMatch(/^Will delivered a conversation to Claude · /);
});

test("following a conversation or an item out of the chat says where it went; other clicks do not", () => {
  const onLeave = vi.fn<(to: ChatLeave) => void>();
  const heard = vi.fn();
  addEventListener(CONVERSATION_LINK_EVENT, heard);
  view(<SharedChat chat={FULL} reload={() => {}} onLeave={onLeave} />);
  fireEvent.click(screen.getByRole("link", { name: "dark-mode-toggle" }));
  expect(onLeave).toHaveBeenLastCalledWith("conversation");
  expect(heard).toHaveBeenCalledTimes(1);
  removeEventListener(CONVERSATION_LINK_EVENT, heard);
  const queueLink = screen.getByRole("link", { name: "T103" });
  queueLink.addEventListener("click", (e) => e.preventDefault());
  fireEvent.click(queueLink);
  expect(onLeave).toHaveBeenLastCalledWith("queue");
  fireEvent.click(screen.getByText("Good, I'll ask for that test."));
  expect(onLeave).toHaveBeenCalledTimes(2);
});

test("links work with no one listening for a leave", () => {
  view(<SharedChat chat={FULL} reload={() => {}} />);
  expect(() => fireEvent.click(screen.getByRole("link", { name: "dark-mode-toggle" }))).not.toThrow();
});

function asPhone(run: () => void) {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    run();
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
}

test("the phone chat has its own Deliver label and no Invite", () =>
  asPhone(() => {
    view(<SharedChat chat={FULL} reload={() => {}} />);
    expect(button("Deliver this conversation to Claude")).toBeTruthy();
    expect(screen.queryByRole("button", { name: "Invite" })).toBeNull();
  }));

test("the drawer has no resize handle and ignores a kept height; on a desktop it keeps Invite", () => {
  localStorage.setItem("chatHeight:p", "300");
  view(<SharedChat chat={FULL} reload={() => {}} drawer />);
  expect(screen.queryByRole("separator")).toBeNull();
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  expect(document.getElementById("chat")!.style.height).toBe("");
  expect(button("Invite")).toBeTruthy();
});

test("the owner's chat with nobody invited and no messages says how to invite", () => {
  view(<SharedChat chat={{ ...NO_CHAT, sharing: true }} reload={() => {}} />);
  expect(screen.getByText("Nobody is invited yet. Invite people on your Tailscale network to read Harness and chat here.")).toBeTruthy();
});

test("on the phone, the empty chat says to invite from the Mac", () =>
  asPhone(() => {
    view(<SharedChat chat={{ ...NO_CHAT, sharing: true }} reload={() => {}} />);
    expect(screen.getByText("Nobody is invited yet. Invite people on your Tailscale network from Harness on the Mac.")).toBeTruthy();
  }));

test("the empty-chat hint is gone once someone is invited, once there are messages, and for a guest", () => {
  const hint = () => document.querySelector(".chat-empty");
  const a = view(<SharedChat chat={{ ...NO_CHAT, invites: INVITES }} reload={() => {}} />);
  expect(hint()).toBeNull();
  a.unmount();
  const b = view(<SharedChat chat={CHAT} reload={() => {}} />);
  expect(hint()).toBeNull();
  b.unmount();
  view(<SharedChat chat={NO_CHAT} reload={() => {}} />, GUEST_ME);
  expect(hint()).toBeNull();
});

test("the sidebar's Chat button names the unread count and opens the chat", () => {
  const onOpen = vi.fn();
  const { rerender } = render(<ChatSidebarButton unread={0} onOpen={onOpen} />);
  expect(screen.getByRole("button", { name: "Chat" }).querySelector(".chat-unread")).toBeNull();
  rerender(<ChatSidebarButton unread={3} onOpen={onOpen} />);
  fireEvent.click(screen.getByRole("button", { name: "Chat, 3 unread" }));
  expect(onOpen).toHaveBeenCalled();
  expect(screen.getByRole("button", { name: "Chat, 3 unread" }).querySelector(".chat-unread")!.textContent).toBe("3");
});

test("the chat's height follows its handle and is kept", () => {
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const chat = document.getElementById("chat")!;
  expect(chat.style.height).toBe("");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Chat height" }), { key: "ArrowUp" });
  expect(chat.style.height).toBe("120px");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Chat height" }), { key: "ArrowUp" });
  expect(chat.style.height).toBe("130px");
  expect(localStorage.getItem("chatHeight:p")).toBe("120");
  fireEvent.keyDown(screen.getByRole("separator", { name: "Chat height" }), { key: "ArrowDown" });
  expect(localStorage.getItem("chatHeight:p")).toBe("130");
});

test("a kept height is used, and a height not yet set is not saved", () => {
  localStorage.setItem("chatHeight:p", "250");
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(document.getElementById("chat")!.style.height).toBe("250px");
});

test("the heading folds the chat's body, and the open state is kept for the project and survives a remount", () => {
  const first = view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const chat = document.getElementById("chat")!;
  const heading = button("Chat");
  expect(heading.getAttribute("aria-expanded")).toBe("true");
  expect(chat.dataset.open).toBe("true");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(false);
  fireEvent.click(heading);
  expect(heading.getAttribute("aria-expanded")).toBe("false");
  expect(chat.dataset.open).toBe("false");
  expect(document.getElementById("chat-body")!.hasAttribute("inert")).toBe(true);
  expect(screen.queryByRole("separator")).toBeNull();
  expect(localStorage.getItem("queueChat:p")).toBe("0");
  first.unmount();
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(button("Chat").getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(button("Chat"));
  expect(button("Chat").getAttribute("aria-expanded")).toBe("true");
  expect(localStorage.getItem("queueChat:p")).toBe("1");
});

test("a closed chat keeps no height, and another project's chat is open", () => {
  localStorage.setItem("queueChat:p", "0");
  localStorage.setItem("chatHeight:p", "250");
  const first = view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  expect(document.getElementById("chat")!.style.height).toBe("");
  first.unmount();
  view(<SharedChat project="q" chat={FULL} reload={() => {}} />);
  expect(button("Chat").getAttribute("aria-expanded")).toBe("true");
});

test("dragging the top edge sets the chat's height, and ending the drag keeps it", () => {
  view(<SharedChat project="p" chat={FULL} reload={() => {}} />);
  const handle = screen.getByRole("separator", { name: "Chat height" });
  Object.assign(handle, { setPointerCapture: vi.fn(), hasPointerCapture: () => true });
  fireEvent.pointerDown(handle, { pointerId: 1 });
  fireEvent.pointerMove(handle, { pointerId: 1, clientY: innerHeight - 300 });
  expect(document.getElementById("chat")!.style.height).toBe("300px");
  fireEvent.lostPointerCapture(handle, { pointerId: 1 });
  expect(localStorage.getItem("chatHeight:p")).toBe("300");
});

test("the drawer's heading is plain text and its body is always open", () => {
  localStorage.setItem("queueChat:", "0");
  view(<SharedChat chat={FULL} reload={() => {}} drawer />);
  expect(screen.getByRole("heading", { name: "Chat" }).querySelector("button")).toBeNull();
  expect(document.getElementById("chat-body")!.getAttribute("data-open")).toBe("true");
});

test("usePhone follows the phone layout", () => {
  const add = vi.spyOn(phoneLayout, "addEventListener");
  const remove = vi.spyOn(phoneLayout, "removeEventListener");
  const { result, unmount } = renderHook(() => usePhone());
  expect(result.current).toBe(false);
  expect(add).toHaveBeenCalledWith("change", expect.any(Function));
  unmount();
  expect(remove).toHaveBeenCalledWith("change", add.mock.calls[0][1]);
});

function sharedHook(embedded: boolean, me: Whoami = GUEST_ME) {
  const openQueue = vi.fn();
  const closeQueue = vi.fn();
  backend({ chat_messages: () => FULL });
  const hook = renderHook(() => useSharedChat(me, embedded, openQueue, closeQueue));
  return { ...hook, openQueue, closeQueue };
}

test("in a drawer, leaving for an item opens the queue and leaves Back to chat, which reopens the chat", async () => {
  const { result, openQueue, closeQueue } = sharedHook(false);
  await waitFor(() => expect(result.current.unread).toBe(4));
  expect(result.current.on).toBe(true);
  act(() => result.current.setOpen(true));
  expect(result.current.unread).toBe(0);
  act(() => result.current.leave("queue"));
  expect(result.current.open).toBe(false);
  expect(result.current.back).toBe(true);
  expect(openQueue).toHaveBeenCalled();
  act(() => result.current.reopen());
  expect(closeQueue).toHaveBeenCalled();
  expect(result.current.open).toBe(true);
  expect(result.current.back).toBe(false);
});

test("leaving for a conversation does not open the queue, and a chat under the queue has nothing unread", async () => {
  const { result, openQueue } = sharedHook(true, OWNER_ME);
  await waitFor(() => expect(result.current.chat).toEqual(FULL));
  expect(result.current.unread).toBe(0);
  act(() => result.current.leave("conversation"));
  expect(openQueue).not.toHaveBeenCalled();
  expect(result.current.back).toBe(true);
});

function drawer(over: Partial<ReturnType<typeof useSharedChat>>) {
  const shared = { chat: FULL, reload: vi.fn(), on: true, open: false, setOpen: vi.fn(), back: false, unread: 0, leave: vi.fn(), reopen: vi.fn(), ...over };
  view(<ChatDrawer shared={shared} />, GUEST_ME);
  return shared;
}

test("the open drawer has a backdrop that closes it", () => {
  const shared = drawer({ open: true });
  expect(document.getElementById("chat")!.className).toBe("chat drawer");
  fireEvent.click(document.querySelector(".chat-backdrop")!);
  expect(shared.setOpen).toHaveBeenCalledWith(false);
});

test("after a link out of the drawer, Back to chat reopens it", () => {
  const shared = drawer({ back: true });
  expect(document.getElementById("chat")).toBeNull();
  fireEvent.click(button("‹ Back to chat"));
  expect(shared.reopen).toHaveBeenCalled();
});

test("a closed drawer with no link followed shows nothing", () => {
  const { container } = render(<ChatDrawer shared={{ chat: FULL, reload: vi.fn(), on: true, open: false, setOpen: vi.fn(), back: false, unread: 0, leave: vi.fn(), reopen: vi.fn() }} />);
  expect(container.innerHTML).toBe("");
});
