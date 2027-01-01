import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { invoke } from "../transport";
import { type CommentThread, type ThreadComment } from "./types";

// The open comment tabs, read every 3 seconds while `owner` (never for a guest or a reader: the comments are the
// owner's alone), the one `picked` (null while a chat's or Slack's tab is; the first when `first` and none is), and its
// comments. A picked tab that is `showing` is marked read; `firstUnreadId` is the first of its comments from others that
// was unread when it showed, kept until another tab shows. `onPicked` changes the pick, which the caller keeps so that
// one tab is picked across chats, Slack and comments.
export function useCommentThreads(owner: boolean, showing: boolean, picked: number | null, first: boolean, onPicked: (id: number | null) => void) {
  const [tick, setTick] = useState({});
  const threads = usePolled<CommentThread[]>("comment_threads", owner ? {} : null, tick).value || [];
  const current = pickedThread(threads, picked, first);
  const comments = usePolled<ThreadComment[]>("comment_thread_comments", current && { id: current.id }, tick);
  const firstUnreadId = useFirstUnreadAtOpen(showing ? current : null, comments.fresh ? comments.value : null);
  const refresh = () => setTick({});
  useMarkShownRead(showing ? current : null, refresh);
  const end = async (id: number) => {
    await invoke("end_comment_thread", { id });
    if (id === current?.id) onPicked(null);
    refresh();
  };
  // Posts the user's reply; a failure is the caller's to show, with the text kept.
  const reply = async (id: number, text: string) => {
    await invoke("reply_to_comment_thread", { id, text });
    refresh();
  };
  return { threads, current, comments: commentsOf(current, comments.value), firstUnreadId, pick: onPicked, end, reply, refresh };
}

// The comments read for the picked thread `current`; none while no thread is picked or they are not read yet.
function commentsOf(current: CommentThread | null, comments: ThreadComment[] | null) {
  return current ? comments || [] : [];
}

// The picked thread; the first when `first` and none is picked; else null.
function pickedThread(threads: CommentThread[], picked: number | null, first: boolean) {
  return threads.find((t) => t.id === picked) || (first ? threads[0] || null : null);
}

// Marks the thread `shown` read while it has unread comments, then calls `onRead`; a failure leaves it unread.
function useMarkShownRead(shown: CommentThread | null, onRead: () => void) {
  useEffect(() => {
    if (shown && shown.unread > 0) invoke("read_comment_thread", { id: shown.id }).then(onRead, () => {});
  }, [shown]);
}

// The first comment from someone else after the read marker that the tab `shown` had when it showed; undefined until
// its comments are read, null when none was unread. Marking it read later moves nothing.
function useFirstUnreadAtOpen(shown: CommentThread | null, comments: ThreadComment[] | null) {
  const [atOpen, setAtOpen] = useState<{ id: number | null; readAt: string | null }>({ id: null, readAt: null });
  const id = shown ? shown.id : null;
  if (atOpen.id !== id) setAtOpen({ id, readAt: shown ? shown.read_at : null });
  if (atOpen.id !== id || !comments) return undefined;
  return firstUnreadAfter(comments, atOpen.readAt);
}

// The id of the first comment from someone else after `readAt` (the first of all when null); null when there is none.
function firstUnreadAfter(comments: ThreadComment[], readAt: string | null) {
  const first = comments.find((c) => !c.mine && (readAt === null || c.created_at > readAt));
  return first ? first.id : null;
}

export type CommentThreadsState = ReturnType<typeof useCommentThreads>;
