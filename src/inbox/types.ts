// What the inbox commands answer with (src-tauri/src/inbox/).
export type AccountStatus = {
  state: "unlinked" | "starting" | "linking" | "connecting" | "connected" | "disconnected";
  // While linking: what the QR code to scan holds, or the emoji to tap on the phone.
  code: string | null;
  emoji?: string | null;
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
};

export const SERVICE_NAMES: Record<string, string> = { whatsapp: "WhatsApp", google_messages: "Text" };

export const KIND_NAMES: Record<string, string> = { image: "Photo", video: "Video", audio: "Voice note", document: "Document", sticker: "Sticker", other: "Message" };
