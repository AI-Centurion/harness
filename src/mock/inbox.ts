import type { Conversation, Email, Message, Person } from "../inbox/types";
import { METER_READING } from "./attachmentFiles";

// The inbox's commands answered with made-up chats.
const now = Math.floor(Date.now() / 1000);
const conversation = (id: number, name: string, last_text: string, more: Partial<Conversation> = {}): Conversation => ({
  id, service: "whatsapp", name, group: false, number: null, muted: false, tab_opened_at: id, unread: 0, last_text, last_kind: "text", last_from_me: false, last_at: now - id * 3000, projects: [], agent_item: null, ...more,
});
const message = (id: number, text: string, more: Partial<Message> = {}): Message => ({
  id, sender: "Maria Smith", from_me: false, kind: "text", text, file_name: "", mime: "", media_version: "", sent_at: now - 9000 + id * 300, edited: false, deleted: false, seen_by_claude: false, email: null, ...more,
});
const conversations = [
  conversation(1, "Maria Smith", "Could you look at the new lease today?", { unread: 2, number: "+44 7700 900111" }),
  conversation(2, "Oak Street project", "Plans attached", { group: true, unread: 5, muted: true, tab_opened_at: null }),
  conversation(3, "+44 7700 900123", "", { last_kind: "audio", number: "+44 7700 900123" }),
  conversation(4, "Tom Baker", "See you Thursday", { last_from_me: true, service: "google_messages" }),
  conversation(5, "Priya Patel", "Do you ship to Leeds?", { service: "instagram" }),
  conversation(6, "Lease renewal, 14 Elm Road", "The landlord agreed to the longer notice period.", { service: "gmail", group: true, unread: 1 }),
  conversation(15, "Daniel Okafor", "Are we still on for the viewing on Saturday?", { service: "messenger", unread: 1 }),
  conversation(7, "Lena Fischer", "Can we move the viewing to 4pm?", { service: "telegram", unread: 1 }),
  conversation(8, "Harbour Street renovation", "Quote from the tiler", { service: "telegram", group: true, unread: 2, last_kind: "document" }),
  conversation(9, "Dan Okafor", "Thanks for connecting. Are you hiring for the Leeds office?", { service: "linkedin", unread: 1 }),
  conversation(10, "Ada Okafor", "Are you coming to the meetup?", { service: "discord", unread: 1 }),
  conversation(11, "Ada, Ben, Chloe", "Chloe: I booked the court for 7", { service: "discord", group: true, unread: 3 }),
  conversation(12, "#general · Tea Club", "@Will Carter which oolong was it?", { service: "discord", group: true, unread: 1, last_kind: "image" }),
  conversation(13, "Sam Lee", "Can you sign off the revised plan before 3?", { service: "teams", unread: 1 }),
  conversation(14, "Riverside site team", "Inspection checklist.xlsx", { service: "teams", group: true, unread: 2, last_kind: "document" }),
];
const messages = [
  message(1, "Morning! Did the landlord get back to you?"),
  message(2, "Yes, he agreed to the longer notice period.", { from_me: true }),
  message(3, "", { kind: "audio" }),
  message(4, "", { kind: "document", file_name: "Smith lease v3.pdf" }),
  message(5, "Could you look at the new lease today?"),
];

// A Telegram group's photo and file.
const renovation = [
  message(71, "The kitchen wall is down.", { sender: "Lena Fischer" }),
  message(72, "", { sender: "Lena Fischer", kind: "image", mime: "image/jpeg", file_name: "kitchen.jpg" }),
  message(73, "Looks great. What did the tiler say?", { from_me: true }),
  message(74, "Quote from the tiler", { sender: "Jonas Weber", kind: "document", mime: "application/pdf", file_name: "Tiling quote.pdf" }),
];

// A Discord server channel where someone mentions the user, with a photo, after messages that opened no tab.
const teaClub = [
  message(121, "Anyone tried the new Taiwanese batch?", { sender: "Ben Hughes" }),
  message(122, "Yes, the second steep is the best", { sender: "Chloe Martin" }),
  message(123, "@Will Carter which oolong was it you brought last week?", { sender: "Ada Okafor", kind: "image", mime: "image/jpeg", file_name: "tin.jpg" }),
];

const maria: Person = { name: "Maria Smith", address: "maria@oak.example", me: false };
const sam: Person = { name: "Sam Lee", address: "sam@oak.example", me: false };
const will: Person = { name: "Will", address: "will@acme.example", me: true };
const email = (more: Partial<Email> = {}): Email => ({ subject: "Lease renewal, 14 Elm Road", recipients: [will], quoted: "", attachments: [], reply_to: [maria], reply_all_cc: [], ...more });
const emails = [
  message(61, "Hi Will, our lease ends in March and we'd like to stay another year.", { sent_at: now - 90_000, email: email() }),
  message(62, "Thanks Maria. I'll ask the landlord about a longer notice period.", { sent_at: now - 86_000, from_me: true, email: email({ recipients: [maria] }) }),
  message(63, "Hi Will,\n\nThe landlord agreed to the longer notice period. The new lease is attached. Could you read clause 7 before we sign on Friday?\n\nSam is copied in, as he'll be paying the deposit.\n\nMaria", {
    sent_at: now - 600,
    email: email({ recipients: [will, sam], reply_all_cc: [sam], quoted: "On Wednesday Will wrote:\n> I'll ask the landlord about a longer notice period.", attachments: [{ part: "1", file_name: "Smith lease v3.pdf", size: 240_000 }] }),
  }),
];
const isEmail = (id: unknown) => conversations.some((c) => c.id === id && c.service === "gmail");

// Microsoft Teams chats: one with Sam, and the site team's group chat with a photo and a shared file.
const teamsChats: Record<number, Message[]> = {
  13: [
    message(91, "Morning Will, the engineer sent the revised plan.", { sender: "Sam Lee", sent_at: now - 7200 }),
    message(92, "Thanks, I'll read it after the site visit.", { from_me: true, sent_at: now - 7000 }),
    message(93, "Can you sign off the revised plan before 3?", { sender: "Sam Lee", sent_at: now - 900, edited: true }),
  ],
  14: [
    message(101, "The new window frames are in.", { sender: "Priya Patel", sent_at: now - 5400 }),
    message(102, "Looks good", { sender: "Priya Patel", kind: "image", file_name: "Picture", mime: "image/jpeg", media_version: "teams-photo", sent_at: now - 5300 }),
    message(103, "", { sender: "Sam Lee", deleted: true, sent_at: now - 3000 }),
    message(104, "", { sender: "Sam Lee", kind: "document", file_name: "Inspection checklist.xlsx", sent_at: now - 1200 }),
  ],
};
const messagesOf = (id: unknown) => (isEmail(id) ? emails : id === 8 ? renovation : id === 12 ? teaClub : (teamsChats[id as number] ?? messages));

export const inboxAnswers = {
  whatsapp_status: () => ({ state: "connected", code: null, account: "+44 7700 900456", error: null }),
  google_messages_status: () => ({ state: "linking", code: null, emoji: "🦊", account: null, error: null }),
  instagram_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
  messenger_status: () => ({ state: "connected", code: null, account: "Will Carter", error: null }),
  telegram_status: () => ({ state: "connected", code: null, account: "Will Carter", error: null }),
  discord_status: () => ({ state: "connected", code: null, account: "Will Carter", error: null }),
  telegram_api_credentials: () => ({ api_id: "1234567", api_hash_saved: true }),
  linkedin_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
  gmail_status: () => ({ state: "connected", code: null, account: "will@acme.example", error: null }),
  teams_status: () => ({ state: "connected", code: null, account: "will@contoso.example", error: null }),
  link_teams: () => null,
  unlink_teams: () => null,
  gmail_tab_emails: () => "primary",
  set_gmail_tab_emails: () => null,
  inbox_conversations: () => conversations,
  inbox_messages: (a?: Record<string, unknown>) => messagesOf(a?.conversation),
  read_inbox_conversation: () => null,
  open_inbox_conversation: () => null,
  end_inbox_conversation: () => null,
  mute_inbox_conversation: () => null,
  send_inbox_message: () => null,
  send_email_reply: () => null,
  save_email_attachment: () => null,
  // A text chat's photos and files (inbox/outgoing_files.rs), up to the Google Messages client's 100 MiB.
  largest_outgoing_file: () => 100 * 1024 * 1024,
  new_outgoing_file: () => "outgoing-1",
  add_outgoing_file_part: () => null,
  remove_outgoing_file: () => null,
  send_inbox_file: () => null,
};

type Args = Record<string, unknown>;

// The queue item Bring in Claude starts.
const INBOX_CLAUDE = 117;

// `inboxAnswers` for a user messaging is on for, who can pick a conversation's projects and bring Claude in, or one it is
// off for, who has no conversations.
export function inboxAnswersWith(messagingOn: boolean) {
  let current = conversations;
  const seen = new Set<number>();
  const change = (id: number, to: Partial<Conversation>) => {
    current = current.map((c) => (c.id === id ? { ...c, ...to } : c));
    return current.find((c) => c.id === id);
  };
  const given = (a: Args) => a as { conversation: number; projects: string[] };
  // What the user sent in each chat, after its messages; each attached file's name, by its id on the "Mac".
  const sent = new Map<number, Message[]>();
  const fileNames = new Map<string, string>();
  const send = (a: Args, more: Partial<Message>) => {
    const list = sent.get(given(a).conversation) ?? [];
    sent.set(given(a).conversation, [...list, message(100 + list.length, "", { from_me: true, sent_at: now + list.length, ...more })]);
    return null;
  };
  return {
    ...inboxAnswers,
    messaging_enabled: () => messagingOn,
    inbox_conversations: () => (messagingOn ? current : []),
    inbox_messages: (a: Args) => [...inboxAnswers.inbox_messages(a), ...(sent.get(given(a).conversation) ?? [])].map((m, i, all) => ({ ...m, seen_by_claude: seen.has(given(a).conversation) && i < all.length - 1 })),
    set_inbox_projects: (a: Args) => change(given(a).conversation, { projects: given(a).projects }),
    bring_claude_into_inbox_conversation: (a: Args) => (seen.add(given(a).conversation), change(given(a).conversation, { agent_item: INBOX_CLAUDE })),
    name_inbox_contact: (a: Args & { name?: string }) => change(given(a).conversation, { name: a.name }),
    update_inbox_claude: (a: Args) => change(given(a).conversation, {}),
    send_inbox_message: (a: Args) => send(a, { text: a.text as string }),
    new_outgoing_file: (a: Args) => {
      const id = `outgoing-${fileNames.size + 1}`;
      fileNames.set(id, a.name as string);
      return id;
    },
    send_inbox_file: (a: Args) => {
      const file_name = fileNames.get(a.file as string) ?? "";
      const isPhoto = /\.(jpe?g|png|gif|webp|heic)$/i.test(file_name);
      return send(a, { kind: isPhoto ? "image" : "document", file_name, mime: isPhoto ? "image/jpeg" : "", media_version: a.file as string });
    },
    // A sent photo shows as the mock's meter reading.
    inbox_attachment: () => METER_READING,
  };
}
