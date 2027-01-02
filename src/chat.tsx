// The chats the owner runs with the people they invite (src-tauri/src/chat.rs, commands/shared.rs). Each chat is about
// the projects in its context, and has its own Claude, which reads only those projects (tools/chat.rs); the people
// invited to it read only those projects too (guest.rs). Under the queue on a desktop, and a drawer on the phone or
// where no queue shows; the phone's top bar opens it.
export { CHAT_POLL_MS, NO_CHATS } from "./chat/types";
export type { Chat, ChatInfo, ChatList, ChatMessage, ChatProject, ChatView, Invite, OpenVote, PaneKind, Recent, VoteResult } from "./chat/types";
export { chatShown, useChats } from "./chat/useChats";
export { chatShownIn, inboxTabKey, rememberChatShown, slackTabKey, tabKind } from "./chat/shownStore";
export type { ChatShown, TabKey } from "./chat/shownStore";
export { CHAT_VIEW_EVENT, followView, useFollowView } from "./chat/followView";
export { logKey, ShownPaneContext, useShownPane, useShowPane } from "./chat/shownPane";
export type { ShownPane } from "./chat/shownPane";
export { chatPeople, placeholder, tone } from "./chat/people";
export type { ChatPerson } from "./chat/people";
export { hhmm, looksLikeQuestion, votes, withQueueLinks } from "./chat/format";
export { VOTE_EVENT } from "./chat/voteEvent";
export { contextProjects } from "./chat/contextProjects";
export { useChatUnread } from "./chat/useChatUnread";
export { ChatButton } from "./chat/ChatButton";
export { useSharedChat } from "./chat/useSharedChat";
export type { ChatLeave, SharedChatState } from "./chat/useSharedChat";
export { SharedChat } from "./chat/SharedChat";
export { VotePopup } from "./chat/VotePopup";
export { ChatDrawer } from "./chat/ChatDrawer";
