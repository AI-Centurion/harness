
// What the main pane can show (useShowPane): Send to Claude types into the pane of a conversation's agent.
export type PaneKind = "log" | "assistant" | "brief" | "archived" | "pr" | "branch-diff" | "file" | "artifact" | "metrics" | "global-metrics";
// What a chat's Claude last showed everyone in the chat (tools/chat.rs `set_view`): a project's page or metrics by its
// id, a queue item or archived item by its number, or a pull request as its repository folder, `#`, and its number.
export type ChatView = { kind: "project" | "brief" | "archived" | "pr" | "metrics"; key: string };
// A chat line by its id and author, for counting the unread ones.
export type Recent = { id: number; author: string };
// `view_seq` counts the views shown, so each window follows a new one once. `all`: the chat is about every project in
// Harness, including ones added later, and `projects` is empty. `recent`: its newest lines, oldest first
// (db/shared.rs RECENT_LIMIT).
export type ChatInfo = { id: number; title: string; created_at: string; all: boolean; projects: string[]; view: ChatView | null; view_seq: number; recent: Recent[] };
// `sharing`: the owner has not switched sharing off in Settings.
export type ChatList = { chats: ChatInfo[]; sharing: boolean };
export type ChatMessage = {
  id: number;
  chat_id: number;
  // A guest's public key, `owner` or `claude`.
  author: string;
  name: string;
  text: string;
  at: string;
  kind: "message" | "claude" | "added" | "vote";
  // The result a `vote` line shows.
  vote: VoteResult | null;
};
// A question put to a vote and not yet closed: `message_id` is its chat line, `name` who started it, and `voted` the
// logins of those who have voted.
export type OpenVote = { id: number; message_id: number; question: string; choices: string[]; name: string; ends_at: string; voted: string[] };
// How a vote ended: each choice with the names of those who chose it and, when the time ran out first, who did not vote.
export type VoteResult = { question: string; timed_out: boolean; tallies: { choice: string; voters: string[] }[]; missed: string[] };
export type Invite = { login: string; name: string; added_at: string };
export type Chat = { chat: ChatInfo; messages: ChatMessage[]; invites: Invite[]; votes: OpenVote[] };
// A project as the chat names it.
export type ChatProject = { id: string; name: string };

export const NO_CHATS: ChatList = { chats: [], sharing: false };
export const CHAT_POLL_MS = 3000;
