import type { Tone } from "../window/SettingsCard";
import type { SettingsIconName } from "../window/SettingsIcon";

export type ServiceId = "slack" | "jira" | "whatsapp" | "google_messages" | "instagram";

// A service Harness can connect to. `messaging`: only for the users messaging is on for. `loses`: what disconnecting
// deletes, for the question before it. `disconnectCommand` also stops a sign-in that has not finished.
export type Service = {
  id: ServiceId;
  name: string;
  icon: SettingsIconName;
  tone: Tone;
  note: string;
  messaging?: boolean;
  disconnectCommand: string;
  loses?: string;
};

const losesChats = (keeper: string) => `Harness deletes its copy of your chats. ${keeper} keeps them.`;

export const SERVICES: Service[] = [
  { id: "slack", name: "Slack", icon: "hash", tone: "tok-built-in", note: "Mentions and threads", disconnectCommand: "slack_sign_out" },
  { id: "jira", name: "Jira", icon: "checkbox", tone: "series-1", note: "Issues in the sidebar", disconnectCommand: "disconnect_jira" },
  { id: "whatsapp", name: "WhatsApp", icon: "whatsapp", tone: "ok", note: "Chats from your phone", messaging: true, disconnectCommand: "unlink_whatsapp", loses: losesChats("Your phone") },
  { id: "google_messages", name: "Google Messages", icon: "speechBox", tone: "accent", note: "Texts from an Android phone", messaging: true, disconnectCommand: "unlink_google_messages", loses: losesChats("Your phone") },
  { id: "instagram", name: "Instagram", icon: "instagram", tone: "pr", note: "Direct messages", messaging: true, disconnectCommand: "unlink_instagram", loses: losesChats("Instagram") },
];

export const COMING_SOON: { name: string; icon: SettingsIconName; tone: Tone; note?: string }[] = [
  { name: "iPhone Messages", icon: "speechBubble", tone: "ok", note: "iMessage and texts" },
  { name: "Facebook Messenger", icon: "facebook", tone: "series-1" },
  { name: "Gmail", icon: "envelope", tone: "error" },
  { name: "Outlook", icon: "envelope", tone: "series-1" },
  { name: "Google Drive", icon: "drive", tone: "ok", note: "Comments and documents" },
  { name: "Microsoft Teams", icon: "teams", tone: "pr" },
  { name: "Telegram", icon: "paperPlane", tone: "accent" },
  { name: "Signal", icon: "speechBubble", tone: "series-1" },
  { name: "Discord", icon: "discord", tone: "pr" },
  { name: "LinkedIn", icon: "linkedin", tone: "series-1" },
];
