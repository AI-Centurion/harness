// The comment thread commands: busy-queue starts with three open comment tabs, the other scenarios with none. Jira issue
// WEB-91 has a new comment from someone else and GitHub pull request #63 two, both unread; GitHub issue #57 is read.
// Reading marks a tab's comments read, End closes it, and a reply is added to its comments as the user's at once. A
// reply that says "fail" is refused, as GitHub or Jira would refuse one.
import type { CommentThread, ThreadComment } from "../comments/types";

type Args = Record<string, unknown>;

const thread = (over: Partial<CommentThread> & Pick<CommentThread, "id" | "source" | "place" | "item" | "title" | "url">): CommentThread => ({ kind: "issue", project: "harness", unread: 0, read_at: null, last_comment_at: null, ...over });

export const COMMENT_THREADS: CommentThread[] = [
  thread({ id: 1, source: "jira", place: "WEB", item: "WEB-91", title: "Checkout button hidden behind the keyboard on small phones", url: "https://acme.atlassian.net/browse/WEB-91", unread: 1, read_at: "2026-12-01T10:00:00.000Z" }),
  thread({ id: 2, source: "github", place: "me/harness", item: "57", title: "Sidebar flickers when a pull request merges", url: "https://github.com/me/harness/issues/57", read_at: "2026-12-01T09:30:00.000Z" }),
  thread({ id: 3, source: "github", place: "me/harness", item: "63", kind: "pull_request", title: "Keep the pull request list while it refreshes", url: "https://github.com/me/harness/pull/63", unread: 2, read_at: "2026-11-30T18:00:00.000Z" }),
];

const comment = (id: string, author: string, created_at: string, body: string, url: string, mine = false): ThreadComment => ({ id, author, mine, body, url, created_at });

export const THREAD_COMMENTS: Record<number, ThreadComment[]> = {
  1: [
    comment("10001", "Priya Shah", "2026-12-01T08:12:00.000Z", "On an iPhone SE the **Pay now** button sits under the keyboard once the card number field has focus.", "https://acme.atlassian.net/browse/WEB-91?focusedCommentId=10001"),
    comment("10002", "Sam Lee", "2026-12-01T09:40:00.000Z", "I can reproduce it in Safari. Chrome scrolls the page; Safari does not.", "https://acme.atlassian.net/browse/WEB-91?focusedCommentId=10002", true),
    comment("10003", "Priya Shah", "2026-12-01T11:05:00.000Z", "Could we scroll the button into view when the field gets focus? Sam, would that work for the release on Friday?", "https://acme.atlassian.net/browse/WEB-91?focusedCommentId=10003"),
  ],
  2: [
    comment("c1001", "ann", "2026-12-01T08:30:00.000Z", "Seen this too on the phone. It happens every time the list refreshes after a merge.", "https://github.com/me/harness/issues/57#issuecomment-1001"),
    comment("c1002", "bo", "2026-12-01T09:15:00.000Z", "Could be the cache being cleared before the new list arrives.", "https://github.com/me/harness/issues/57#issuecomment-1002"),
  ],
  3: [
    comment("c2001", "me", "2026-11-30T17:20:00.000Z", "This keeps the old list on screen until the new one has arrived, which fixes #57.", "https://github.com/me/harness/pull/63#issuecomment-2001", true),
    comment("r3001", "bo", "2026-12-01T09:02:00.000Z", "Requested changes.", "https://github.com/me/harness/pull/63#pullrequestreview-3001"),
    comment("l4001", "bo", "2026-12-01T09:03:00.000Z", "`src/prs/usePullRequests.ts`:\n\nThis keeps a list from another folder when the folder changes; key it by folder.", "https://github.com/me/harness/pull/63#discussion_r4001"),
  ],
};

const MY_NAME = { jira: "Sam Lee", github: "me" };

export function commentAnswers(busy: boolean) {
  let threads = busy ? COMMENT_THREADS.map((t) => ({ ...t })) : [];
  const comments: Record<number, ThreadComment[]> = busy ? { ...THREAD_COMMENTS } : {};
  const newest = (id: number) => comments[id]?.at(-1)?.created_at ?? null;
  const read = (id: number) => (threads = threads.map((t) => (t.id === id ? { ...t, unread: 0, read_at: newest(id) } : t)));
  return {
    comment_threads: () => threads,
    comment_thread_comments: (a: Args) => comments[a.id as number] ?? [],
    read_comment_thread: (a: Args) => void read(a.id as number),
    end_comment_thread: (a: Args) => void (threads = threads.filter((t) => t.id !== a.id)),
    reply_to_comment_thread: (a: Args) => {
      const t = threads.find((t) => t.id === a.id);
      if (!t) throw "That comment thread is gone.";
      if (a.text === "fail") throw "GitHub refused the comment: HTTP 403.";
      const n = (comments[t.id] ?? []).length + 1;
      comments[t.id] = [...(comments[t.id] ?? []), comment(`reply-${n}`, MY_NAME[t.source], new Date().toISOString(), a.text as string, t.url, true)];
      read(t.id);
    },
  };
}
