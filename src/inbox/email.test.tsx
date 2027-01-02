// An email thread in Collaborate: its emails folded and open, what each quotes and carries, and the reply.
import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, button, calls, chat, stub } from "../chat/chat.helpers";
import { inboxAnswers } from "../mock/inbox";
import { type Conversation, type Message } from "./types";

const LEASE = inboxAnswers.inbox_conversations().find((c) => c.service === "gmail")!;
const EMAILS = inboxAnswers.inbox_messages({ conversation: LEASE.id });
const NEWEST = EMAILS[EMAILS.length - 1];

// Collaborate with the lease's thread picked, `conversation` and `messages` in place of the mock's.
async function open(answers: Record<string, () => unknown> = {}, messages: Message[] = EMAILS, conversation: Conversation = LEASE) {
  backend({ ...inboxAnswers, ...answers });
  const shared = stub();
  const inbox = { ...shared.inbox, conversations: [conversation], tabs: [conversation], current: conversation, messages };
  chat({ ...shared, inbox });
  await act(async () => {});
  return inbox;
}
const heading = (text: RegExp) => screen.getByRole("button", { name: text });
const reply = () => screen.getByRole("textbox", { name: "Reply" }) as HTMLTextAreaElement;

test("a thread shows its account and subject, its newest email open and the earlier ones folded", async () => {
  await open();
  expect(screen.getByText("Gmail · will@acme.example")).toBeTruthy();
  expect(screen.getByRole("heading", { name: LEASE.name })).toBeTruthy();
  expect(screen.getByText("to you, Sam Lee")).toBeTruthy();
  const first = heading(/^Maria Smith Hi Will, our lease ends/);
  expect(first.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(first);
  expect(first.getAttribute("aria-expanded")).toBe("true");
  expect(screen.getByText("to you")).toBeTruthy();
});

test("the earlier emails an email quotes show on a click", async () => {
  await open();
  expect(screen.queryByText(/On Wednesday Will wrote/)).toBeNull();
  fireEvent.click(button("Earlier emails"));
  expect(screen.getByText(/On Wednesday Will wrote/)).toBeTruthy();
});

test("a click on an attached file saves it, and says why it could not", async () => {
  await open({ save_email_attachment: () => Promise.reject("Google refused this") });
  await act(async () => void fireEvent.click(button(/Smith lease v3\.pdf · 240 KB/)));
  expect(calls("save_email_attachment")).toEqual([{ message: NEWEST.id, part: "1" }]);
  expect(screen.getByText("Google refused this")).toBeTruthy();
});

test("a reply goes to everyone with ⌘↩, and Enter alone starts a new line", async () => {
  await open();
  expect(screen.getByText("To Maria Smith, Sam Lee")).toBeTruthy();
  fireEvent.change(reply(), { target: { value: "Will do" } });
  fireEvent.keyDown(reply(), { key: "Enter" });
  expect(calls("send_email_reply")).toEqual([]);
  await act(async () => void fireEvent.keyDown(reply(), { key: "Enter", metaKey: true }));
  expect(calls("send_email_reply")).toEqual([{ message: NEWEST.id, text: "Will do", senderOnly: false }]);
  await waitFor(() => expect(reply().value).toBe(""));
});

test("a reply to the sender only leaves out the others", async () => {
  await open();
  fireEvent.change(screen.getByRole("combobox", { name: "Who the reply goes to" }), { target: { value: "sender" } });
  expect(screen.getByText("To Maria Smith")).toBeTruthy();
  fireEvent.change(reply(), { target: { value: "Just you" } });
  await act(async () => void fireEvent.click(button("Send")));
  expect(calls("send_email_reply")).toEqual([{ message: NEWEST.id, text: "Just you", senderOnly: true }]);
});

test("with nobody else on the email there is no choice of who to reply to, and a failed reply stays", async () => {
  await open({ send_email_reply: () => Promise.reject("Could not reach Google.") }, EMAILS.slice(0, 1));
  expect(screen.queryByRole("combobox")).toBeNull();
  fireEvent.change(reply(), { target: { value: "Hello" } });
  await act(async () => void fireEvent.click(button("Send")));
  expect(screen.getByText("Could not reach Google.")).toBeTruthy();
  expect(reply().value).toBe("Hello");
  fireEvent.change(reply(), { target: { value: "" } });
});

test("with Claude in, a line sits above the first email it has not seen", async () => {
  const messages = EMAILS.map((m, i) => ({ ...m, seen_by_claude: i < 2 }));
  await open({}, messages, { ...LEASE, agent_item: 117, projects: ["api"] });
  expect(screen.getByText("claude unseen from this point").nextElementSibling!.textContent).toContain("clause 7");
  expect(button("Update with unseen messages (1)")).toBeTruthy();
});

test("an Outlook thread shows its own account, quotes, files and reply to all, as a Gmail thread does", async () => {
  const quote = inboxAnswers.inbox_conversations().find((c) => c.service === "outlook")!;
  const emails = inboxAnswers.inbox_messages({ conversation: quote.id });
  const newest = emails[emails.length - 1];
  await open({}, emails, quote);
  expect(screen.getByText("Outlook · will@acme-homes.example")).toBeTruthy();
  expect(screen.getByRole("heading", { name: quote.name })).toBeTruthy();
  fireEvent.click(button("Earlier emails"));
  expect(screen.getByText(/Sent: Tuesday/)).toBeTruthy();
  await act(async () => void fireEvent.click(button(/Elm Road kitchen quote\.pdf · 180 KB/)));
  expect(calls("save_email_attachment")).toEqual([{ message: newest.id, part: "AAMkAD-quote" }]);
  expect(screen.getByText("To Priya Shah, Maria Smith")).toBeTruthy();
  fireEvent.change(reply(), { target: { value: "Thanks, the 12th works" } });
  await act(async () => void fireEvent.click(button("Send")));
  expect(calls("send_email_reply")).toEqual([{ message: newest.id, text: "Thanks, the 12th works", senderOnly: false }]);
});
