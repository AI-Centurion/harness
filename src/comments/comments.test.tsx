// The comment tabs: the hook that reads them, their tabs in Collaborate, the thread's view and its reply box.
import { act, fireEvent, render, renderHook, screen, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, button, calls, chat, stub, tab } from "../chat/chat.helpers";
import { useSharedChat } from "../chat";
import { COMMENT_THREADS, commentAnswers, THREAD_COMMENTS } from "../mock/comments";
import { slackAnswers } from "../mock/slack";
import { CHATS, makeShared, OWNER_ME, PEOPLE, sharedAnswers } from "../mock/shared";
import { followSession } from "../follow/session";
import { SLACK_THREADS } from "../mock/slack";
import { CommentThreadView } from "./CommentThreadView";
import { GitHubIcon, JiraIcon, PullIcon } from "../icons";
import { CommentBox } from "./CommentBox";
import { CommentSourceIcon, useCommentTabs } from "./CommentTabs";
import { useCommentThreads } from "./useCommentThreads";

const [WEB_91, ISSUE_57, PULL_63] = COMMENT_THREADS;

const commentState = (over = {}) => ({ threads: COMMENT_THREADS, current: null, comments: [], firstUnreadId: null, pick: vi.fn(), end: vi.fn(async () => {}), reply: vi.fn(async () => {}), refresh: vi.fn(), ...over });

test("the owner's comment threads are read, the first picked when asked, and a shown one marked read, its first unread comment kept", async () => {
  backend(commentAnswers(true));
  const { result } = renderHook(() => useCommentThreads(true, true, null, true, () => {}));
  await waitFor(() => expect(result.current.current?.id).toBe(WEB_91.id));
  await waitFor(() => expect(result.current.firstUnreadId).toBe("10003"));
  await waitFor(() => expect(calls("read_comment_thread")).toEqual([{ id: WEB_91.id }]));
  await waitFor(() => expect(result.current.threads[0].unread).toBe(0));
  expect(result.current.firstUnreadId).toBe("10003");
});

test("a guest or reader reads no comment threads", async () => {
  backend(commentAnswers(true));
  const { result } = renderHook(() => useCommentThreads(false, true, null, true, () => {}));
  await act(async () => {});
  expect(result.current.threads).toEqual([]);
  expect(calls("comment_threads")).toEqual([]);
});

test("ending the picked tab clears the pick and closes the tab", async () => {
  backend(commentAnswers(true));
  const picked = vi.fn();
  const { result } = renderHook(() => useCommentThreads(true, false, ISSUE_57.id, false, picked));
  await waitFor(() => expect(result.current.current?.id).toBe(ISSUE_57.id));
  await act(() => result.current.end(ISSUE_57.id));
  expect(picked).toHaveBeenCalledWith(null);
  await waitFor(() => expect(result.current.threads.map((t) => t.id)).toEqual([WEB_91.id, PULL_63.id]));
});

test("a reply is posted and the threads read again; ending a tab that is not picked keeps the pick", async () => {
  backend(commentAnswers(true));
  const picked = vi.fn();
  const { result } = renderHook(() => useCommentThreads(true, false, ISSUE_57.id, false, picked));
  await waitFor(() => expect(result.current.comments.length).toBe(THREAD_COMMENTS[ISSUE_57.id].length));
  await act(() => result.current.reply(ISSUE_57.id, "Fixed in #63."));
  expect(calls("reply_to_comment_thread")).toEqual([{ id: ISSUE_57.id, text: "Fixed in #63." }]);
  await waitFor(() => expect(result.current.comments.at(-1)?.body).toBe("Fixed in #63."));
  await act(() => result.current.end(WEB_91.id));
  expect(picked).not.toHaveBeenCalled();
  expect(calls("end_comment_thread")).toEqual([{ id: WEB_91.id }]);
});

test("in a thread never read, the first comment from someone else is the first unread", async () => {
  const [priya, mine] = THREAD_COMMENTS[WEB_91.id];
  backend({ comment_threads: () => [{ ...WEB_91, read_at: null }], comment_thread_comments: () => [mine, priya] });
  const { result } = renderHook(() => useCommentThreads(true, true, null, true, () => {}));
  await waitFor(() => expect(result.current.firstUnreadId).toBe(priya.id));
});

test("in a thread read to the end, no comment is the first unread", async () => {
  backend(commentAnswers(true));
  const { result } = renderHook(() => useCommentThreads(true, true, ISSUE_57.id, false, () => {}));
  await waitFor(() => expect(result.current.firstUnreadId).toBeNull());
  expect(result.current.comments).toHaveLength(THREAD_COMMENTS[ISSUE_57.id].length);
});

test("a thread that cannot be marked read stays unread and shown", async () => {
  backend({ ...commentAnswers(true), read_comment_thread: () => Promise.reject("database is locked") });
  const { result } = renderHook(() => useCommentThreads(true, true, PULL_63.id, false, () => {}));
  await waitFor(() => expect(calls("read_comment_thread")).toEqual([{ id: PULL_63.id }]));
  await act(async () => {});
  expect([result.current.current?.id, result.current.current?.unread]).toEqual([PULL_63.id, 2]);
});

test("the comment tabs sit between the Slack and the chat tabs, with a dot while unread, and the picked one shows its thread", () => {
  backend();
  const comments = commentState({ current: PULL_63, comments: THREAD_COMMENTS[PULL_63.id], firstUnreadId: "r3001" });
  chat(stub({ comments }));
  const names = screen.getAllByRole("tab").map((t) => t.textContent);
  expect(names.slice(0, 3)).toEqual([`WEB-91 ${WEB_91.title}`, `#57 ${ISSUE_57.title}`, `#63 ${PULL_63.title}`]);
  expect(screen.getAllByRole("img", { name: /unread/ }).map((d) => d.getAttribute("aria-label"))).toEqual(["1 unread", "2 unread"]);
  expect(screen.getByRole("tab", { name: /^#63/ }).getAttribute("aria-selected")).toBe("true");
  expect(tab("Queue jump").getAttribute("aria-selected")).toBe("false");
  expect(screen.queryByRole("textbox", { name: "Message" })).toBeNull();
  expect(document.querySelector(".comment-new")?.nextElementSibling?.textContent).toContain("Requested changes.");
  fireEvent.click(screen.getByRole("link", { name: `#63 ${PULL_63.title}` }));
  expect(calls("open_url")).toEqual([{ url: PULL_63.url }]);
  fireEvent.click(tab(`#57 ${ISSUE_57.title}`));
  expect(comments.pick).toHaveBeenCalledWith(ISSUE_57.id);
  fireEvent.click(button(`End #63 ${PULL_63.title}`));
  expect(comments.end).toHaveBeenCalledWith(PULL_63.id);
  fireEvent.change(screen.getByRole("textbox", { name: "Add a comment" }), { target: { value: "Keyed by folder now." } });
  fireEvent.click(button("Comment"));
  expect(comments.reply).toHaveBeenCalledWith(PULL_63.id, "Keyed by folder now.");
});

test("a reply that fails keeps its text and shows why; one that is posted clears the box", async () => {
  backend();
  const reply = vi.fn().mockRejectedValueOnce("GitHub refused the comment: HTTP 403.").mockResolvedValueOnce(undefined);
  render(<CommentThreadView thread={ISSUE_57} comments={THREAD_COMMENTS[ISSUE_57.id]} firstUnreadId={null} onReply={reply} />);
  const box = screen.getByRole("textbox", { name: "Add a comment" }) as HTMLTextAreaElement;
  fireEvent.change(box, { target: { value: "Fixed in #63." } });
  fireEvent.click(button("Comment"));
  expect(await screen.findByText("GitHub refused the comment: HTTP 403.")).toBeTruthy();
  expect(box.value).toBe("Fixed in #63.");
  fireEvent.click(button("Comment"));
  await waitFor(() => expect(box.value).toBe(""));
  expect(reply.mock.calls).toEqual([["Fixed in #63."], ["Fixed in #63."]]);
  expect(document.querySelector(".comment-new")).toBeNull();
});

test("one tab is picked across chats, Slack and comments, and unread comment threads count in the heading", async () => {
  backend({ ...slackAnswers(true), ...commentAnswers(true) });
  const { result } = renderHook(() => useSharedChat(OWNER_ME, true, () => {}, () => {}, []));
  await waitFor(() => expect(result.current.comments.threads.length).toBe(3));
  await waitFor(() => expect(result.current.slack.threads.length).toBeGreaterThan(0));
  act(() => result.current.pickComment(ISSUE_57.id));
  expect([result.current.comments.current?.id, result.current.slack.current]).toEqual([ISSUE_57.id, null]);
  const slackId = result.current.slack.threads[0].id;
  act(() => result.current.pickSlack(slackId));
  expect([result.current.comments.current, result.current.slack.current?.id]).toEqual([null, slackId]);
  const unreadSlack = result.current.slack.threads.filter((t) => t.unread > 0).length;
  expect(result.current.unreadConversations).toBe(unreadSlack + 2);
});

test("each comment tab picks and ends its own thread, and a comment's time opens it in the browser", () => {
  backend();
  const onPick = vi.fn();
  const onEnd = vi.fn();
  const { result } = renderHook(() => useCommentTabs({ threads: COMMENT_THREADS, current: null, onPick, onEnd }));
  result.current[1].onPick();
  result.current[2].end?.onEnd();
  expect([onPick.mock.calls, onEnd.mock.calls]).toEqual([[[ISSUE_57.id]], [[PULL_63.id]]]);
  const first = THREAD_COMMENTS[PULL_63.id].at(-1)!;
  render(<CommentThreadView thread={PULL_63} comments={[first]} firstUnreadId={null} onReply={vi.fn()} />);
  fireEvent.click(document.querySelector(`a[href="${first.url}"]`)!);
  expect(calls("open_url")).toEqual([{ url: first.url }]);
});

test("a tab is unread only with unread comments, and shows where its thread is", () => {
  const { result } = renderHook(() => useCommentTabs({ threads: COMMENT_THREADS, current: null, onPick: vi.fn(), onEnd: vi.fn() }));
  expect(result.current.map((t) => t.unread)).toEqual([true, false, true]);
  const { container } = render(<>{result.current.map((t) => t.tab)}</>);
  expect(container.querySelectorAll(".chat-tab-dot")).toHaveLength(2);
  const html = (node: React.ReactNode) => render(<>{node}</>).container.innerHTML;
  expect(COMMENT_THREADS.map((t) => html(<CommentSourceIcon thread={t} />))).toEqual([html(<JiraIcon />), html(<GitHubIcon />), html(<PullIcon />)]);
});

test("the comment box is disabled while empty and while sending, and shows no error once sent", async () => {
  let finish = () => {};
  const onSend = vi.fn(() => new Promise<void>((resolve) => (finish = resolve)));
  const { container } = render(<CommentBox project={null} draftKey="comment-box-test" onSend={onSend} />);
  expect(button("Comment").disabled).toBe(true);
  expect(container.querySelector(".error")).toBeNull();
  fireEvent.change(screen.getByRole("textbox", { name: "Add a comment" }), { target: { value: " Thanks " } });
  fireEvent.click(button("Comment"));
  expect(button("Sending…").disabled).toBe(true);
  expect((screen.getByRole("textbox", { name: "Add a comment" }) as HTMLTextAreaElement).readOnly).toBe(true);
  await act(async () => finish());
  expect(onSend).toHaveBeenCalledWith("Thanks");
  expect(container.querySelector(".error")).toBeNull();
  expect(button("Comment").disabled).toBe(true);
});

test("ending a tab while none is picked, and a comment as old as the read marker is read", async () => {
  const [, c1002] = THREAD_COMMENTS[ISSUE_57.id];
  backend({ ...commentAnswers(true), comment_threads: () => [{ ...ISSUE_57, read_at: c1002.created_at }] });
  const picked = vi.fn();
  const { result } = renderHook(() => useCommentThreads(true, true, null, true, picked));
  await waitFor(() => expect(result.current.firstUnreadId).toBeNull());
  const none = renderHook(() => useCommentThreads(true, false, null, false, picked));
  await act(() => none.result.current.end(ISSUE_57.id));
  expect(picked).not.toHaveBeenCalled();
});

test("while the chats are off, the first comment tab is picked when no Slack tab is, and Collaborate shows for one thread", async () => {
  backend({ ...commentAnswers(true), comment_threads: () => [WEB_91] });
  const { result } = renderHook(() => useSharedChat(OWNER_ME, true, () => {}, () => {}, []));
  await waitFor(() => expect(result.current.comments.current?.id).toBe(WEB_91.id));
  expect([result.current.chatsOn, result.current.on]).toEqual([false, true]);
});

test("while the chats are off, one Slack thread alone shows Collaborate", async () => {
  backend({ ...slackAnswers(true), slack_threads: () => [SLACK_THREADS[0]] });
  const { result } = renderHook(() => useSharedChat(OWNER_ME, true, () => {}, () => {}, []));
  await waitFor(() => expect(result.current.slack.threads).toHaveLength(1));
  expect([result.current.comments.current, result.current.on]).toEqual([null, true]);
});

test("while a comment tab is picked the chat is neither open nor read; picking the chat opens and reads it", async () => {
  const shared = makeShared(OWNER_ME, PEOPLE, undefined, CHATS);
  shared.sharing = true;
  backend({ ...sharedAnswers(shared), ...commentAnswers(true) });
  const { result } = renderHook(() => useSharedChat(OWNER_ME, false, () => {}, () => {}, []));
  await waitFor(() => expect(result.current.comments.threads).toHaveLength(3));
  await waitFor(() => expect(result.current.current).not.toBeNull());
  act(() => result.current.pickComment(ISSUE_57.id));
  act(() => result.current.setOpen(true));
  const chat = result.current.current!.id;
  await waitFor(() => expect(result.current.comments.current?.id).toBe(ISSUE_57.id));
  expect(result.current.unreadBy[chat]).toBeGreaterThan(0);
  expect(followSession().chat).toBeNull();
  act(() => result.current.pick(chat));
  await waitFor(() => expect(result.current.unreadBy[chat]).toBe(0));
  expect(followSession().chat).toBe(chat);
});

test("with the chats on but none left, the shared chat has no chat open", async () => {
  const shared = makeShared(OWNER_ME, PEOPLE, undefined, []);
  shared.sharing = true;
  backend(sharedAnswers(shared));
  const { result } = renderHook(() => useSharedChat(OWNER_ME, false, () => {}, () => {}, []));
  act(() => result.current.setOpen(true));
  await waitFor(() => expect(result.current.chatsOn).toBe(true));
  expect(result.current.current).toBeNull();
});
