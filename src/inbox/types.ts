// What the inbox commands answer with (src-tauri/src/inbox/).
export type AccountStatus = {
  // password: Telegram asks for the account's two-step password.
  state: "unlinked" | "starting" | "linking" | "password" | "connecting" | "connected" | "disconnected";
  // While linking: what the QR code to scan holds, or the emoji to tap on the phone.
  code: string | null;
  emoji?: string | null;
  // While asking for the password: the hint the user gave with it.
  password_hint?: string | null;
  account: string | null;
  error: string | null;
};

export type Conversation = {
  id: number;
  service: string;
  name: string;
  group: boolean;
  // The phone number of the one person it is with; null for a group, or while Harness does not know it.
  number: string | null;
  muted: boolean;
  // When its tab in Collaborate opened, in milliseconds since 1970; null while it has none.
  tab_opened_at: number | null;
  unread: number;
  last_text: string;
  last_kind: string;
  last_from_me: boolean;
  last_at: number;
  // The ids of the projects the user says it is about, in the order picked.
  projects: string[];
  // The queue item the user brought Claude in as, while it runs.
  agent_item: number | null;
};

export type Person = {
  // Empty when the email gave none.
  name: string;
  address: string;
  // Whether it is the user.
  me: boolean;
};

// What an email has beyond a chat message.
export type Email = {
  subject: string;
  recipients: Person[];
  // The earlier emails quoted under its text.
  quoted: string;
  // `part`: which part of the email the file is. `size` is in bytes.
  attachments: { part: string; file_name: string; size: number }[];
  // Who a reply goes to, and who else a reply to all is copied to.
  reply_to: Person[];
  reply_all_cc: Person[];
};

export type Message = {
  id: number;
  sender: string;
  from_me: boolean;
  kind: "text" | "image" | "video" | "audio" | "document" | "sticker" | "other";
  text: string;
  file_name: string;
  mime: string;
  // Differs once other media takes the place of the message's.
  media_version: string;
  sent_at: number;
  edited: boolean;
  deleted: boolean;
  // Whether the conversation's Claude has been given it.
  seen_by_claude: boolean;
  // Null for a chat message.
  email: Email | null;
};

export const personName = (p: Person) => p.name || p.address;

export const SERVICE_NAMES: Record<string, string> = { whatsapp: "WhatsApp", google_messages: "Text", instagram: "Instagram", messenger: "Messenger", telegram: "Telegram", discord: "Discord", linkedin: "LinkedIn", gmail: "Gmail", teams: "Teams" };

export const KIND_NAMES: Record<string, string> = { image: "Photo", video: "Video", audio: "Voice note", document: "Document", sticker: "Sticker", other: "Message" };
