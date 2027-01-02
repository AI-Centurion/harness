import type { Tone } from "../window/SettingsCard";
import type { SettingsIconName } from "../window/SettingsIcon";

export type ServiceId = "slack" | "jira" | "whatsapp" | "google_messages" | "instagram" | "messenger" | "telegram" | "discord" | "linkedin" | "gmail" | "teams" | "google";

// A service Harness can connect to. `messaging`: only for the users messaging is on for. `cancelCommand`: stops
// a sign-in that has not finished.
export type Service = {
  id: ServiceId;
  name: string;
  icon: SettingsIconName;
  tone: Tone;
  note: string;
  messaging?: boolean;
  cancelCommand?: string;
};

export const SERVICES: Service[] = [
  { id: "slack", name: "Slack", icon: "hash", tone: "tok-built-in", note: "Mentions and threads", cancelCommand: "slack_cancel_sign_in" },
  { id: "jira", name: "Jira", icon: "checkbox", tone: "series-1", note: "Issues in the sidebar" },
  { id: "whatsapp", name: "WhatsApp", icon: "whatsapp", tone: "ok", note: "Chats from your phone", messaging: true, cancelCommand: "unlink_whatsapp" },
  { id: "google_messages", name: "Google Messages", icon: "speechBox", tone: "accent", note: "Texts from an Android phone", messaging: true, cancelCommand: "unlink_google_messages" },
  { id: "instagram", name: "Instagram", icon: "instagram", tone: "pr", note: "Direct messages", messaging: true, cancelCommand: "unlink_instagram" },
  { id: "messenger", name: "Facebook Messenger", icon: "messenger", tone: "series-1", note: "Chats of your personal account", messaging: true, cancelCommand: "unlink_messenger" },
  { id: "telegram", name: "Telegram", icon: "telegram", tone: "accent", note: "Chats and groups", messaging: true, cancelCommand: "unlink_telegram" },
  { id: "discord", name: "Discord", icon: "discord", tone: "pr", note: "Direct messages and mentions", messaging: true, cancelCommand: "unlink_discord" },
  { id: "linkedin", name: "LinkedIn", icon: "linkedin", tone: "series-1", note: "Messages", messaging: true, cancelCommand: "unlink_linkedin" },
  { id: "gmail", name: "Gmail", icon: "envelope", tone: "pr", note: "Read and answer email", messaging: true, cancelCommand: "unlink_gmail" },
  { id: "teams", name: "Microsoft Teams", icon: "teams", tone: "pr", note: "Chats from a work or school account", messaging: true, cancelCommand: "unlink_teams" },
  { id: "google", name: "Google", icon: "drive", tone: "ok", note: "Drive documents and contacts", messaging: true, cancelCommand: "google_cancel_sign_in" },
];

export const COMING_SOON: { name: string; icon: SettingsIconName; tone: Tone; note?: string }[] = [
  { name: "iPhone Messages", icon: "speechBubble", tone: "ok", note: "iMessage and texts" },
  { name: "Outlook", icon: "envelope", tone: "series-1" },
  { name: "Signal", icon: "speechBubble", tone: "series-1" },
];
