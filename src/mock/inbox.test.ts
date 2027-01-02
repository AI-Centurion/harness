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
  const email = on.inbox_conversations().find((c) => c.service === "gmail")!;
  const chat = on.inbox_conversations().find((c) => c.service === "whatsapp")!;
  expect(on.inbox_messages({ conversation: email.id }).every((m) => m.email !== null)).toBe(true);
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
  const statuses = [inboxAnswers.whatsapp_status(), inboxAnswers.google_messages_status(), inboxAnswers.instagram_status(), inboxAnswers.messenger_status(), inboxAnswers.telegram_status(), inboxAnswers.discord_status(), inboxAnswers.linkedin_status(), inboxAnswers.gmail_status(), inboxAnswers.teams_status()];
  expect(statuses.map((s) => s.state)).toEqual(["connected", "linking", "unlinked", "connected", "connected", "connected", "unlinked", "connected", "connected"]);
  expect(inboxAnswers.gmail_tab_emails()).toBe("primary");
  const unchanging = ["set_gmail_tab_emails", "read_inbox_conversation", "open_inbox_conversation", "end_inbox_conversation", "mute_inbox_conversation", "send_inbox_message", "send_email_reply", "save_email_attachment", "add_outgoing_file_part", "remove_outgoing_file", "send_inbox_file", "link_teams", "unlink_teams"] as const;
  expect(unchanging.map((command) => inboxAnswers[command]())).toEqual(unchanging.map(() => null));
  expect(inboxAnswers.new_outgoing_file()).toBe("outgoing-1");
});

test("what is sent in a chat follows its messages: each file as a photo or document, then the text", () => {
  const on = inboxAnswersWith(true);
  const tom = on.inbox_conversations().find((c) => c.service === "google_messages")!;
  const photo = on.new_outgoing_file({ name: "Meter reading.jpg" });
  const lease = on.new_outgoing_file({ name: "Signed lease.pdf" });
  on.send_inbox_file({ conversation: tom.id, file: photo });
  on.send_inbox_file({ conversation: tom.id, file: lease });
  on.send_inbox_message({ conversation: tom.id, text: "Both attached" });
  const sent = on.inbox_messages({ conversation: tom.id }).slice(-3);
  expect(sent.map((m) => [m.kind, m.file_name, m.text, m.from_me])).toEqual([["image", "Meter reading.jpg", "", true], ["document", "Signed lease.pdf", "", true], ["text", "", "Both attached", true]]);
  expect(on.inbox_messages({ conversation: 1 }).some((m) => m.text === "Both attached")).toBe(false);
  expect(on.inbox_attachment()).toMatch(/^data:image\/svg\+xml;base64,/);
  // A file the mock never saved is sent as a document with no name.
  on.send_inbox_file({ conversation: tom.id, file: "outgoing-99" });
  expect(on.inbox_messages({ conversation: tom.id }).at(-1)!.file_name).toBe("");
});

test("a Telegram group has a photo and a file, and the API credentials are saved", () => {
  const on = inboxAnswersWith(true);
  const group = on.inbox_conversations().find((c) => c.service === "telegram" && c.group)!;
  expect(on.inbox_messages({ conversation: group.id }).map((m) => m.kind)).toEqual(["text", "image", "text", "document"]);
  expect(inboxAnswers.telegram_api_credentials()).toEqual({ api_id: "1234567", api_hash_saved: true });
});

test("a Teams chat has an edited message, and a Teams group a photo, a deleted message and a file", () => {
  const on = inboxAnswersWith(true);
  const chat = on.inbox_conversations().find((c) => c.service === "teams" && !c.group)!;
  const group = on.inbox_conversations().find((c) => c.service === "teams" && c.group)!;
  expect(on.inbox_messages({ conversation: chat.id }).at(-1)!.edited).toBe(true);
  expect(on.inbox_messages({ conversation: group.id }).map((m) => [m.kind, m.deleted])).toEqual([["text", false], ["image", false], ["text", true], ["document", false]]);
});

test("Discord has a direct message, a group, and a server channel whose newest message mentions the user with a photo", () => {
  const on = inboxAnswersWith(true);
  const discord = on.inbox_conversations().filter((c) => c.service === "discord");
  expect(discord.map((c) => c.group)).toEqual([false, true, true]);
  const server = discord.find((c) => c.name.startsWith("#"))!;
  const newest = on.inbox_messages({ conversation: server.id }).at(-1)!;
  expect([newest.kind, newest.text]).toEqual(["image", "@Will Carter which oolong was it you brought last week?"]);
});
