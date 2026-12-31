import { fireEvent, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { SLACK_THREADS } from "../mock/slack";
import { SlackView } from "../slack/SlackView";
import { OWNER_ME } from "../mock/shared";
import { MeContext } from "../sharing";
import { SharedChat, type SharedChatState } from "../chat";
import { chat, FULL, stub } from "./chat.helpers";

// A list whose first unread line sits 250px below its top before it scrolls; jsdom lays nothing out and keeps no
// scroll position.
const tops = new WeakMap<Element, number>();
const proto = HTMLOListElement.prototype;
beforeEach(() => {
  Object.defineProperty(proto, "scrollHeight", { configurable: true, get: () => 1000 });
  Object.defineProperty(proto, "scrollTop", { configurable: true, get() { return tops.get(this) ?? 0; }, set(v: number) { tops.set(this, v); } });
  Object.defineProperty(proto, "scrollTo", { configurable: true, value(this: HTMLElement, _x: number, y: number) { this.scrollTop = y; } });
  Object.defineProperty(HTMLLIElement.prototype, "getBoundingClientRect", { configurable: true, value(this: HTMLElement) { return { top: this.hasAttribute("data-first-unread") ? 250 - (this.parentElement?.scrollTop ?? 0) : 0 } as DOMRect; } });
});
afterEach(() => {
  for (const key of ["scrollHeight", "scrollTop", "scrollTo"]) delete (proto as unknown as Record<string, unknown>)[key];
  delete (HTMLLIElement.prototype as unknown as Record<string, unknown>).getBoundingClientRect;
});
const list = () => document.querySelector<HTMLOListElement>(".chat-messages")!;
const marked = () => list().querySelectorAll("[data-first-unread]");

test("a chat that shows starts at the first line others posted after the last one seen, and a new line takes it to the end", () => {
  // The owner had seen up to line 3; line 4 is the owner's own, so Daniel's line 6 is the first unread.
  const ui = (shared: SharedChatState) => (
    <MeContext.Provider value={OWNER_ME}>
      <SharedChat shared={shared} projects={[]} slackProjects={[]} onProject={() => {}} />
    </MeContext.Provider>
  );
  const { rerender } = render(ui(stub({ seenAtOpen: 3 })));
  expect(marked()).toHaveLength(1);
  expect(marked()[0].textContent).toContain(FULL.messages.find((m) => m.id === 6)!.text);
  expect(list().scrollTop).toBe(250);
  rerender(ui(stub({ seenAtOpen: 3, chat: { ...FULL, messages: [...FULL.messages, { ...FULL.messages[0], id: 99 }] } })));
  expect(list().scrollTop).toBe(1000);
});

test("a chat with every line seen starts at its end", () => {
  chat(stub({ seenAtOpen: 99 }));
  expect(marked()).toHaveLength(0);
  expect(list().scrollTop).toBe(1000);
});

test("a Slack conversation shown with unread messages starts at the first of them, and keeps there as more come", () => {
  const thread = { ...SLACK_THREADS[0], id: 950 };
  const messages = [0, 1, 2, 3].map((i) => ({ ts: `176590000${i}.0001`, user: "U1", name: "ann", text: `line ${i}`, mention: false, files: [], forwarded: [] }));
  const { rerender } = render(<SlackView thread={thread} messages={messages} firstUnreadTs={messages[2].ts} onMute={() => {}} />);
  expect(marked()[0].textContent).toContain("line 2");
  expect(list().scrollTop).toBe(250);
  rerender(<SlackView thread={thread} messages={[...messages, { ...messages[0], ts: "1765900009.0001", text: "line 9" }]} firstUnreadTs={messages[2].ts} onMute={() => {}} />);
  expect(list().scrollTop).toBe(250);
});

test("a Slack conversation shown again after it landed on its first unread message starts at its end", () => {
  const thread = { ...SLACK_THREADS[0], id: 951 };
  const messages = [0, 1, 2].map((i) => ({ ts: `176590000${i}.0001`, user: "U1", name: "ann", text: `line ${i}`, mention: false, files: [], forwarded: [] }));
  const { unmount } = render(<SlackView thread={thread} messages={messages} firstUnreadTs={messages[1].ts} onMute={() => {}} />);
  expect(list().scrollTop).toBe(250);
  unmount();
  render(<SlackView thread={thread} messages={messages} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(1000);
});

test("a Slack conversation the user scrolled after it landed stays where they left it as messages come", () => {
  const thread = { ...SLACK_THREADS[0], id: 952 };
  const messages = [0, 1, 2].map((i) => ({ ts: `176590000${i}.0001`, user: "U1", name: "ann", text: `line ${i}`, mention: false, files: [], forwarded: [] }));
  const { rerender } = render(<SlackView thread={thread} messages={messages} firstUnreadTs={messages[1].ts} onMute={() => {}} />);
  expect(list().scrollTop).toBe(250);
  fireEvent.wheel(list());
  list().scrollTop = 100;
  fireEvent.scroll(list());
  rerender(<SlackView thread={thread} messages={[...messages, { ...messages[0], ts: "1765900009.0001", text: "line 9" }]} firstUnreadTs={messages[1].ts} onMute={() => {}} />);
  expect(list().scrollTop).toBe(100);
});

test("a landed Slack conversation whose first unread line goes keeps where it landed", () => {
  const thread = { ...SLACK_THREADS[0], id: 953 };
  const messages = [0, 1, 2].map((i) => ({ ts: `176590000${i}.0001`, user: "U1", name: "ann", text: `line ${i}`, mention: false, files: [], forwarded: [] }));
  const { rerender } = render(<SlackView thread={thread} messages={messages} firstUnreadTs={messages[1].ts} onMute={() => {}} />);
  expect(list().scrollTop).toBe(250);
  rerender(<SlackView thread={thread} messages={messages} firstUnreadTs={null} onMute={() => {}} />);
  expect(list().scrollTop).toBe(250);
});
