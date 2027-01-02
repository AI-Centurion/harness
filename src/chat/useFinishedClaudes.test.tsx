import { renderHook } from "@testing-library/react";
import { beforeEach, expect, test } from "vitest";
import { makeItem } from "../mock/fixtures";
import { SLACK_THREADS } from "../mock/slack";
import { type QueueItem } from "../util";
import { type SlackThread } from "../slack/types";
import { useFinishedClaudes } from "./useFinishedClaudes";

// #launch, tab 3, whose Claude is item 300.
const LAUNCH = SLACK_THREADS[2];
const claude = (working: boolean) => [makeItem({ id: 300, agent_working: working })];
type Props = { threads: SlackThread[] | null; workers: QueueItem[]; onScreen: number | null };

const render = (initialProps: Props) => renderHook(({ threads, workers, onScreen }: Props) => [...useFinishedClaudes(threads, workers, onScreen, "slackClaudeFinished")], { initialProps });

beforeEach(() => localStorage.clear());

test("a Claude that stops working marks its tab until the tab is on screen; one first seen idle does not", () => {
  const { result, rerender } = render({ threads: SLACK_THREADS, workers: claude(false), onScreen: null });
  expect(result.current).toEqual([]);
  rerender({ threads: SLACK_THREADS, workers: claude(true), onScreen: null });
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: null });
  expect(result.current).toEqual([LAUNCH.id]);
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: 1 });
  expect(result.current).toEqual([LAUNCH.id]);
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: LAUNCH.id });
  expect(result.current).toEqual([]);
});

test("a Claude that finishes while its tab is on screen leaves no mark", () => {
  const { result, rerender } = render({ threads: SLACK_THREADS, workers: claude(true), onScreen: LAUNCH.id });
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: LAUNCH.id });
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: null });
  expect(result.current).toEqual([]);
});

test("polls before the tabs or the Claude are read change nothing", () => {
  const { result, rerender } = render({ threads: SLACK_THREADS, workers: claude(true), onScreen: null });
  rerender({ threads: null, workers: claude(false), onScreen: null });
  rerender({ threads: SLACK_THREADS, workers: [], onScreen: null });
  expect(result.current).toEqual([]);
  rerender({ threads: SLACK_THREADS, workers: claude(false), onScreen: null });
  expect(result.current).toEqual([LAUNCH.id]);
});

test("a Claude that finishes while the app is closed still marks its tab, and a closed tab's entry is dropped", () => {
  const first = render({ threads: SLACK_THREADS, workers: claude(true), onScreen: null });
  first.unmount();
  const { result, rerender } = render({ threads: SLACK_THREADS, workers: claude(false), onScreen: null });
  expect(result.current).toEqual([LAUNCH.id]);
  rerender({ threads: SLACK_THREADS.filter((t) => t.id !== LAUNCH.id), workers: claude(false), onScreen: null });
  expect(JSON.parse(localStorage.getItem("slackClaudeFinished") ?? "")).toEqual({});
});

test("a new Claude in the same tab starts unmarked", () => {
  const { result, rerender } = render({ threads: SLACK_THREADS, workers: claude(true), onScreen: null });
  const withNewClaude = SLACK_THREADS.map((t) => (t.id === LAUNCH.id ? { ...t, agent_item: 301 } : t));
  rerender({ threads: withNewClaude, workers: [makeItem({ id: 301, agent_working: false })], onScreen: null });
  expect(result.current).toEqual([]);
});

test("unreadable or empty saved state starts with no tab marked", () => {
  localStorage.setItem("slackClaudeFinished", "{not json");
  expect(render({ threads: SLACK_THREADS, workers: claude(false), onScreen: null }).result.current).toEqual([]);
  localStorage.setItem("slackClaudeFinished", "null");
  expect(render({ threads: SLACK_THREADS, workers: claude(false), onScreen: null }).result.current).toEqual([]);
});
