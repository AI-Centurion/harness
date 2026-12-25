import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { FromMac } from "../follow/messages";
import { CURSOR_MS, followAnswers, PAGE_MS } from "./follow";
import { scenarioFrom } from "./scenarios";

const busy = scenarioFrom("?scenario=busy-queue");
const chat = busy.shared.chats.find((c) => c.info.title === "Queue jump")!.info.id;

let got: FromMac[];
beforeEach(() => {
  vi.useFakeTimers();
  got = [];
  document.elementFromPoint = () => null;
});
afterEach(() => vi.useRealTimers());

function join(wanted: string | null) {
  const answers = followAnswers(busy, wanted);
  answers.join_follow_session({ chat, onMessage: { onmessage: (m: FromMac) => got.push(m) } });
  vi.advanceTimersByTime(1);
  return { send: (op: string) => answers.send_to_follow_session({ message: { op } }), leave: answers.leave_follow_session };
}
const people = () => got.filter((m) => m.people).at(-1)!;

test("the others follow this window when it presents, and move their cursors until it stops", () => {
  const { send } = join(null);
  expect(people()).toMatchObject({ presenter: null, you: 1 });
  send("present");
  expect(people().presenter).toBe(1);
  expect(people().people!.map((p) => p.following)).toEqual(people().people!.map((p) => p.id !== 1));
  vi.advanceTimersByTime(CURSOR_MS);
  expect(got.at(-1)!.pointers).toHaveLength(people().people!.length - 1);
  send("stop_presenting");
  const { length } = got;
  vi.advanceTimersByTime(CURSOR_MS * 3);
  expect(got).toHaveLength(length);
});

test("with ?follow=following another person presents page after page", () => {
  const { send, leave } = join("following");
  const pages = () => got.flatMap((m) => m.view?.page?.brief ?? []);
  expect(pages()).toHaveLength(1);
  vi.advanceTimersByTime(PAGE_MS);
  expect(new Set(pages()).size).toBe(2);
  send("stop_following");
  vi.advanceTimersByTime(PAGE_MS);
  expect(pages()).toHaveLength(2);
  send("follow");
  expect(pages()).toHaveLength(3);
  leave();
});

test("with ?follow=hidden the presenter is on a page this person may not see", () => {
  const { leave } = join("hidden");
  expect(got.at(-1)).toEqual({ hidden: true });
  leave();
});
