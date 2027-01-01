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
  muted: boolean;
  // When its tab in Collaborate opened, in milliseconds since 1970; null while it has none.
  tab_opened_at: number | null;
  unread: number;
  last_text: string;
  last_kind: string;
  last_from_me: boolean;
  last_at: number;
};

export type Message = {
  id: number;
  sender: string;
  from_me: boolean;
  kind: "text" | "image" | "video" | "audio" | "document" | "sticker" | "other";
  text: string;
  file_name: string;
  mime: string;
  sent_at: number;
  edited: boolean;
  deleted: boolean;
};

export const SERVICE_NAMES: Record<string, string> = { whatsapp: "WhatsApp", google_messages: "Text", instagram: "Instagram" };

export const KIND_NAMES: Record<string, string> = { image: "Photo", video: "Video", audio: "Voice note", document: "Document", sticker: "Sticker", other: "Message" };
