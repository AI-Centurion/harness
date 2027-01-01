import { conversationOpener, type ShowConversationDeps } from "./showConversation";

// The version line's plus button: starts an issue-report conversation in the hidden System project (made on first
// use, so the project list loads again) and opens it there, whether the sidebar lists System or not.
export function issueReport(d: ShowConversationDeps) {
  return conversationOpener(d, "start_issue_report");
}
