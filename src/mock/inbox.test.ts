// The mock's conversations show only when messaging is on, as in the app.
import { expect, test } from "vitest";
import { inboxAnswers, inboxAnswersWith } from "./inbox";

test("conversations are there only when it is on", () => {
  const on = inboxAnswersWith(true);
  expect([on.messaging_enabled(), on.inbox_conversations()]).toEqual([true, inboxAnswers.inbox_conversations()]);
  const off = inboxAnswersWith(false);
  expect([off.messaging_enabled(), off.inbox_conversations()]).toEqual([false, []]);
});

test("an email thread's messages are emails, and a chat's are not", () => {
  const on = inboxAnswersWith(true);
  const threads = on.inbox_conversations().filter((c) => c.service === "gmail" || c.service === "outlook");
  const chat = on.inbox_conversations().find((c) => c.service === "whatsapp")!;
  expect(threads.map((t) => t.service)).toEqual(["gmail", "outlook"]);
  for (const thread of threads) expect(on.inbox_messages({ conversation: thread.id }).every((m) => m.email !== null)).toBe(true);
  expect(on.inbox_messages({ conversation: threads[0].id })).not.toEqual(on.inbox_messages({ conversation: threads[1].id }));
  expect(on.inbox_messages({ conversation: chat.id }).every((m) => m.email === null)).toBe(true);
});

test("naming a contact renames its conversation, and Claude has then seen all but the newest message", () => {
  const on = inboxAnswersWith(true);
  const [{ id }] = on.inbox_conversations();
  on.name_inbox_contact({ conversation: id, name: "Maria Jones" });
  expect(on.inbox_conversations()[0].name).toBe("Maria Jones");
  on.bring_claude_into_inbox_conversation({ conversation: id });
  expect(on.inbox_messages({ conversation: id }).map((m) => m.seen_by_claude)).toEqual([true, true, true, true, false]);
});

test("every service has a status, and what changes nothing in the mock answers null", () => {
  expect([inboxAnswers.whatsapp_status(), inboxAnswers.google_messages_status(), inboxAnswers.instagram_status(), inboxAnswers.gmail_status(), inboxAnswers.outlook_status()].map((s) => s.state)).toEqual(["connected", "linking", "unlinked", "connected", "connected"]);
  expect([inboxAnswers.gmail_tab_emails(), inboxAnswers.outlook_tab_emails()]).toEqual(["primary", "focused"]);
  const unchanging = ["set_gmail_tab_emails", "set_outlook_tab_emails", "read_inbox_conversation", "open_inbox_conversation", "end_inbox_conversation", "mute_inbox_conversation", "send_inbox_message", "send_email_reply", "save_email_attachment"] as const;
  expect(unchanging.map((command) => inboxAnswers[command]())).toEqual(unchanging.map(() => null));
});
