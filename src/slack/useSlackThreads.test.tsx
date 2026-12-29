// The Slack tabs' hook beyond opening a tab: closing, muting, projects, Claude, and Slack failing to answer.
import { act, renderHook, waitFor } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { backend, calls } from "../chat/chat.helpers";
import { slackAnswers, SLACK_THREADS } from "../mock/slack";
import { AGENT_LINK_EVENT } from "../util";
import { useSlackScroll } from "./useSlackScroll";
import { useSlackThreads } from "./useSlackThreads";

test("ending or muting the picked tab picks none, so the first shows; another tab's leaves the pick", async () => {
  backend(slackAnswers(true));
  const { result } = renderHook(() => useSlackThreads(true, false, true, []));
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  act(() => result.current.pick(3));
  await act(() => result.current.end(2));
  expect(result.current.current?.id).toBe(3);
  await act(() => result.current.muteSender(3));
  expect(calls("mute_slack_sender")).toEqual([{ id: 3 }]);
  await waitFor(() => expect(result.current.current?.id).toBe(1));
});

test("the tab's projects are saved and Bring in Claude opens no conversation when none started", async () => {
  backend({ ...slackAnswers(true), bring_claude_into_slack_thread: () => ({ ...SLACK_THREADS[0], agent_item: null }) });
  const { result } = renderHook(() => useSlackThreads(true, false, true, []));
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  const saved = await act(() => result.current.setProjects(1, ["web"]));
  expect((saved as { projects: string[] }).projects).toEqual(["web"]);
  const opened = vi.fn();
  addEventListener(AGENT_LINK_EVENT, opened);
  await act(() => result.current.bringIn(1));
  removeEventListener(AGENT_LINK_EVENT, opened);
  expect(calls("bring_claude_into_slack_thread")).toEqual([{ id: 1 }]);
  expect(opened).not.toHaveBeenCalled();
});

test("a tab shows its first unread message though Slack's sign-in and the marking read fail", async () => {
  const answers = slackAnswers(true);
  backend({
    ...answers,
    slack_status: () => Promise.reject("offline"),
    read_slack_thread: () => Promise.reject("offline"),
  });
  const { result } = renderHook(() => useSlackThreads(true, true, true, []));
  await waitFor(() => expect(result.current.firstUnreadTs).toBe("1765900120.000300"));
  expect(calls("read_slack_thread")).toEqual([{ id: 1 }]);
  expect(result.current.current?.unread).toBe(2);
});

test("with no list on screen, placing and scrolling do nothing", () => {
  const { result, unmount } = renderHook(() => useSlackScroll({ current: null }, 1, true, []));
  result.current.onScroll();
  result.current.onLoadCapture();
  unmount();
});

test("signed out of Slack, the tab still shows its first unread message", async () => {
  const answers = slackAnswers(true);
  backend({ ...answers, slack_status: () => ({ ...answers.slack_status(), workspace: null }) });
  const { result } = renderHook(() => useSlackThreads(true, true, true, []));
  await waitFor(() => expect(result.current.firstUnreadTs).toBe("1765900120.000300"));
});

// A list 200px high holding `height` px of messages, with no line marked unread.
const fakeList = (height: number) => ({ scrollTop: 0, scrollHeight: height, clientHeight: 200, querySelector: () => null }) as unknown as HTMLElement;
// Shows the thread `id` in `list`, gives it to the user's wheel and scrolls it to `top`, then shows another and it again.
function scrollAndReturn(id: number, list: HTMLElement, top: number, byUser: boolean) {
  const { result, rerender } = renderHook(({ thread }) => useSlackScroll({ current: list }, thread, false, []), { initialProps: { thread: id } });
  if (byUser) result.current.onWheel();
  list.scrollTop = top;
  result.current.onScroll();
  rerender({ thread: id + 1 });
  rerender({ thread: id });
  return list.scrollTop;
}

test("a scroll the user did not make leaves the list at its end", () => {
  expect(scrollAndReturn(960, fakeList(1000), 300, false)).toBe(1000);
  expect(scrollAndReturn(962, fakeList(1000), 300, true)).toBe(300);
});

test("a list scrolled to just under 24px from its end follows the newest message, and at 24px stays put", () => {
  expect(scrollAndReturn(964, fakeList(1000), 777, true)).toBe(1000);
  expect(scrollAndReturn(966, fakeList(1000), 776, true)).toBe(776);
});

test("a list that grows taller goes to its new end", () => {
  const observed: (() => void)[] = [];
  const Real = globalThis.ResizeObserver;
  globalThis.ResizeObserver = class {
    constructor(changed: () => void) {
      observed.push(changed);
    }
    observe() {}
    disconnect() {}
  } as unknown as typeof ResizeObserver;
  const list = fakeList(1000);
  renderHook(() => useSlackScroll({ current: list }, 968, false, []));
  globalThis.ResizeObserver = Real;
  (list as { scrollHeight: number }).scrollHeight = 1500;
  observed.forEach((changed) => changed());
  expect(list.scrollTop).toBe(1500);
});

test("a tab picked while the last one's messages still show finds its first unread message in its own messages", async () => {
  backend(slackAnswers(true));
  const { result, rerender } = renderHook(({ showing }) => useSlackThreads(true, showing, true, []), { initialProps: { showing: false } });
  await waitFor(() => expect(result.current.current?.id).toBe(1));
  act(() => result.current.pick(2));
  rerender({ showing: true });
  await waitFor(() => expect(result.current.firstUnreadTs).toBeNull());
  act(() => result.current.pick(1));
  await waitFor(() => expect(result.current.firstUnreadTs).toBe("1765900120.000300"));
});

test("a shown tab with one unread message is marked read", async () => {
  const answers = slackAnswers(true);
  backend({ ...answers, slack_threads: () => answers.slack_threads().map((t) => ({ ...t, unread: Math.min(t.unread, 1) })) });
  renderHook(() => useSlackThreads(true, true, true, []));
  await waitFor(() => expect(calls("read_slack_thread")).toEqual([{ id: 1 }]));
});
