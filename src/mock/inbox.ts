import type { Conversation, Message } from "../inbox/types";

// The inbox's commands answered with made-up chats.
const now = Math.floor(Date.now() / 1000);
const conversation = (id: number, name: string, last_text: string, more: Partial<Conversation> = {}): Conversation => ({
  id, service: "whatsapp", name, group: false, muted: false, tab_opened_at: id, unread: 0, last_text, last_kind: "text", last_from_me: false, last_at: now - id * 3000, ...more,
});
const message = (id: number, text: string, more: Partial<Message> = {}): Message => ({
  id, sender: "Maria Smith", from_me: false, kind: "text", text, file_name: "", mime: "", sent_at: now - 9000 + id * 300, edited: false, deleted: false, ...more,
});
const conversations = [
  conversation(1, "Maria Smith", "Could you look at the new lease today?", { unread: 2 }),
  conversation(2, "Oak Street project", "Plans attached", { group: true, unread: 5, muted: true, tab_opened_at: null }),
  conversation(3, "+44 7700 900123", "", { last_kind: "audio" }),
  conversation(4, "Tom Baker", "See you Thursday", { last_from_me: true, service: "google_messages" }),
  conversation(5, "Priya Patel", "Do you ship to Leeds?", { service: "instagram" }),
];
const messages = [
  message(1, "Morning! Did the landlord get back to you?"),
  message(2, "Yes, he agreed to the longer notice period.", { from_me: true }),
  message(3, "", { kind: "audio" }),
  message(4, "", { kind: "document", file_name: "Smith lease v3.pdf" }),
  message(5, "Could you look at the new lease today?"),
];

export const inboxAnswers = {
  whatsapp_status: () => ({ state: "connected", code: null, account: "+44 7700 900456", error: null }),
  google_messages_status: () => ({ state: "linking", code: null, emoji: "🦊", account: null, error: null }),
  instagram_status: () => ({ state: "unlinked", code: null, account: null, error: null }),
  inbox_conversations: () => conversations,
  inbox_messages: () => messages,
  read_inbox_conversation: () => null,
  open_inbox_conversation: () => null,
  end_inbox_conversation: () => null,
  mute_inbox_conversation: () => null,
  send_inbox_message: () => null,
  draft_inbox_reply: () => "Hi Maria, I'll read it this afternoon and come back to you by [time].",
};

// `inboxAnswers` for a user messaging is on for, or one it is off for, who has no conversations.
export const inboxAnswersWith = (messagingOn: boolean) => ({
  ...inboxAnswers,
  messaging_enabled: () => messagingOn,
  inbox_conversations: () => (messagingOn ? conversations : []),
});
