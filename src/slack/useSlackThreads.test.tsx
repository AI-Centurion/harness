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
