import { useEffect, useState } from "react";
import { type QueueItem } from "../util";
import { isReadOnly, type Whoami } from "../sharing";
import { tabName } from "../slack/channelName";
import { useSlackThreads } from "../slack/useSlackThreads";
import { useCommentThreads } from "../comments/useCommentThreads";
import { commentTabName } from "../comments/CommentTabs";
import { useInbox } from "../inbox/useInbox";
import { chatShown, useChats } from "./useChats";
import { useFollowView } from "./followView";
import { useChatUnread } from "./useChatUnread";
import { useChatOpen } from "./useChatOpen";
import { useIsFollowing } from "../follow/session";
import { useOpenChat } from "../follow/useOpenChat";

// Where a link in the chat leads: `queue` for an item, `pane` for a project opened from the chat's context.
export type ChatLeave = "queue" | "pane";

// What the sidebar narrows to: the open tab's title and its projects.
export type ChatFocus = { title: string; projects: string[] };

// How many collaborations have at least one unread message: the chats with unread lines, and the Slack conversations
// and comment threads in `threads` with unread messages, however many messages each has.
export function countUnreadConversations(unreadBy: Record<number, number>, threads: { unread: number }[]) {
  return Object.values(unreadBy).filter((n) => n > 0).length + threads.filter((t) => t.unread > 0).length;
}

// The chats' state for App: the chats, the open tab's chat, whether they show, the drawer, the unread counts (lines per
// chat in `unreadBy`, and in `unreadConversations` the number of chats and Slack conversations with any; `seenAtOpen`: the open
// chat's last line seen before it showed, so the view can start at the first unread line), the Back to chat button that a link followed out of the drawer leaves,
// `showing`: the chat is open and not minimised, and `focus`: the open tab's chat or conversation while it shows,
// whose projects alone the sidebar lists; never an All chat, which has every project. `embedded`: the chat shows under
// the queue. `chatsOn`: the chats show (sharing is on, or this is a guest); `on`: Collaborate shows, for the chats or for
// the owner's open Slack, WhatsApp and text conversations and comment threads, which have tabs before the chats'. One tab is
// picked across the four: picking one clears the others' pick. `workers`: the queue's running agents, among them the Claude of
// each Slack, WhatsApp and text conversation.
export function useSharedChat(me: Whoami, embedded: boolean, openQueue: () => void, closeQueue: () => void, workers: QueueItem[]) {
  const chats = useChats();
  const fold = useChatOpen();
  const [open, setOpen] = useState(false);
  const [back, setBack] = useState(false);
  const chatsOn = chatShown(me, chats.list);
  const showing = embedded ? fold.open : open;
  const [pickedComment, setPickedComment] = useState<number | null>(null);
  const [pickedInbox, setPickedInbox] = useState<number | null>(null);
  const slack = useSlackThreads(!isReadOnly(me), showing, !chatsOn && pickedComment === null && pickedInbox === null, workers);
  const comments = useCommentThreads(!isReadOnly(me), showing, pickedComment, !chatsOn && !slack.current && pickedInbox === null, setPickedComment);
  const inbox = useInbox(!isReadOnly(me), showing, pickedInbox, !chatsOn && !slack.current && !comments.current, workers, setPickedInbox);
  const on = chatsOn || slack.threads.length > 0 || comments.threads.length > 0 || inbox.conversations.length > 0;
  // The chat's tab shows while no Slack conversation's or comment thread's is picked.
  const chatShowing = !slack.current && !comments.current && !inbox.current;
  const { byChat: unreadBy, seenAtOpen } = useChatUnread(chats.list.chats, me, showing && chatShowing && chats.current ? chats.current.id : null);
  const unreadConversations = countUnreadConversations(unreadBy, [...slack.threads, ...comments.threads, ...inbox.tabs]);
  useFollowView(chatsOn ? chats.current : null);
  useOpenChat(chatsOn && showing && chatShowing && chats.current ? chats.current.id : null, chats.list.chats.map((c) => c.id));
  // On a phone the open chat covers the page a presenter shows.
  const following = useIsFollowing();
  useEffect(() => {
    if (following) setOpen(false);
  }, [following]);
  const leave = (to: ChatLeave) => {
    setOpen(false);
    setBack(true);
    if (to === "queue") openQueue();
  };
  const reopen = () => {
    setBack(false);
    closeQueue();
    setOpen(true);
  };
  const pick = (id: number) => (slack.pick(null), setPickedComment(null), setPickedInbox(null), chats.pick(id));
  const pickSlack = (id: number) => (setPickedComment(null), setPickedInbox(null), slack.pick(id));
  const pickComment = (id: number) => (slack.pick(null), setPickedInbox(null), setPickedComment(id));
  const pickInbox = (id: number) => (slack.pick(null), setPickedComment(null), setPickedInbox(id));
  // Opens a tab for a WhatsApp or text conversation that may have none, and picks it.
  const openInbox = (id: number) => (slack.pick(null), setPickedComment(null), inbox.open(id));
  // Opens a Slack conversation's tab, as its row in the sidebar does.
  const openSlack = (id: number) => {
    pickSlack(id);
    if (!embedded) return setOpen(true);
    openQueue();
    fold.show();
  };
  const focused = slack.current
    ? { title: tabName(slack.current), projects: slack.current.projects }
    : comments.current
      ? { title: commentTabName(comments.current), projects: [comments.current.project] }
      : inbox.current
        ? inbox.current.projects.length > 0
          ? { title: inbox.current.name, projects: inbox.current.projects }
          : null
        : chatsOn && !chats.current?.all
        ? chats.current
        : null;
  const focus: ChatFocus | null = showing && focused ? { title: focused.title, projects: focused.projects } : null;
  return { ...chats, pick, pickSlack, pickComment, pickInbox, openInbox, slack, comments, inbox, openSlack, fold, chatsOn, on, showing, open, setOpen, back, unreadConversations, unreadBy, seenAtOpen, leave, reopen, focus };
}

export type SharedChatState = ReturnType<typeof useSharedChat>;
