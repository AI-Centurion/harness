import type { Conversation, Message } from "../inbox/types";

// iPhone Messages in the mock: a one-to-one chat, a group with a photo, and connecting, which with
// `?iphoneMessagesAccess=missing` first needs Full Disk Access.

type MissingAccess = "full_disk_access" | "automation";

// A made-up photo: a climbing wall at dusk.
const PHOTO = `data:image/svg+xml,${encodeURIComponent(
  `<svg xmlns="http://www.w3.org/2000/svg" width="320" height="240"><defs><linearGradient id="sky" x2="0" y2="1"><stop offset="0" stop-color="#f4a261"/><stop offset="1" stop-color="#264653"/></linearGradient></defs><rect width="320" height="240" fill="url(#sky)"/><path d="M0 240L90 70l60 90 50-60 120 140z" fill="#2a2a2a"/><circle cx="250" cy="60" r="22" fill="#ffe8a3"/></svg>`,
)}`;

export const IPHONE_CONVERSATIONS: Partial<Conversation>[] = [
  { name: "Anna Kim", number: "+44 7700 900777", unread: 1, last_text: "Are we still on for lunch tomorrow?" },
  { name: "Climbing on Saturday", group: true, unread: 2, last_text: "", last_kind: "image" },
];

// Each chat's messages, by its place in IPHONE_CONVERSATIONS.
export function iphoneMessages(chat: number, now: number): Message[] {
  const message = (id: number, sender: string, text: string, more: Partial<Message> = {}): Message => ({
    id, sender, from_me: false, kind: "text", text, file_name: "", mime: "", media_version: "", sent_at: now - 7200 + id * 600, edited: false, deleted: false, seen_by_claude: false, email: null, ...more,
  });
  if (chat === 0)
    return [
      message(71, "Anna Kim", "Hi! Did the contract come through?"),
      message(72, "Anna Kim", "Yes, signed this morning.", { from_me: true }),
      message(73, "Anna Kim", "Are we still on for lunch tomorrow?"),
    ];
  return [
    message(81, "Ben Carter", "Who's in for the wall at 10?"),
    message(82, "Ben Carter", "Me!", { from_me: true }),
    message(83, "Chloe Adams", "In. Here's the new route they set", { edited: true }),
    message(84, "Chloe Adams", "", { kind: "image", file_name: "IMG_0135.HEIC", mime: "image/heic" }),
  ];
}

// The answers, and whether the chats are connected, so that the inbox shows them.
export function iphoneMessagesAnswers(accessMissing: boolean) {
  let missing: MissingAccess | null = accessMissing ? "full_disk_access" : null;
  let linked = !accessMissing;
  const status = () => ({ state: linked ? "connected" : "unlinked", code: null, account: linked ? "Messages on this Mac" : null, error: null, missing_access: missing });
  const answers = {
    iphone_messages_status: status,
    link_iphone_messages: () => ((linked = missing === null), null),
    unlink_iphone_messages: () => ((linked = false), null),
    // As if the user turned Harness on in System Settings.
    open_iphone_messages_access: () => ((missing = null), null),
    inbox_attachment: () => PHOTO,
  };
  return { answers, isConnected: () => linked };
}
