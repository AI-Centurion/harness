import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { lastStream, PAGE, peopleMessage, PRIYA, streams, viewMessage, WILL } from "./follow.helpers";
import { followSession, isFollowing, isPresenting, leaveEndedChat, onPointers, setDrawing, setOpenChat } from "./session";

vi.mock("../transport/followStream", () => import("./follow.helpers"));

beforeEach(() => {
  vi.useFakeTimers();
  setOpenChat(4);
});
afterEach(() => {
  leaveEndedChat();
  setOpenChat(null);
  streams.length = 0;
  vi.useRealTimers();
});

const followPriya = () => {
  lastStream().receive(peopleMessage(PRIYA, [WILL]));
  lastStream().receive(viewMessage(PAGE, { menu: { value: true } }));
};

test("joins the open chat's session and moves with it while nobody presents", () => {
  expect(lastStream().chat).toBe(4);
  setOpenChat(5);
  expect(streams.map((s) => [s.chat, s.ended])).toEqual([[4, true], [5, false]]);
});

test("stays in its chat while following, and moves to the open one after", () => {
  followPriya();
  setOpenChat(null);
  expect([isFollowing(), followSession().chat]).toEqual([true, 4]);
  lastStream().receive(peopleMessage(PRIYA));
  expect(followSession()).toMatchObject({ chat: null, presenter: null });
});

test("keeps the presenter's page and applies only the states that changed", () => {
  followPriya();
  const { menu } = followSession().states;
  lastStream().receive(viewMessage(null, { menu: { value: true }, tab: { value: "a" } }));
  expect(followSession()).toMatchObject({ page: PAGE, states: { menu: { value: true }, tab: { value: "a" } } });
  expect(followSession().states.menu).toBe(menu);
  lastStream().receive(viewMessage(null, { menu: null }));
  expect(followSession().states).toEqual({ tab: { value: "a" } });
});

test("drops the presenter's page when they are on something hidden, and when following ends", () => {
  followPriya();
  lastStream().receive({ hidden: true });
  expect(followSession()).toMatchObject({ hidden: true, page: null, states: {} });
  lastStream().receive(peopleMessage(null));
  expect(followSession()).toMatchObject({ hidden: false, followed: PRIYA });
});

test("does not show a view that arrives after this person stopped following", () => {
  followPriya();
  lastStream().receive(peopleMessage(PRIYA));
  lastStream().receive(viewMessage(PAGE));
  expect(followSession().page).toBeNull();
});

test("turns drawing off when presenting ends", () => {
  lastStream().receive(peopleMessage(WILL));
  setDrawing(true);
  expect([isPresenting(), followSession().drawing]).toEqual([true, true]);
  lastStream().receive(peopleMessage(null));
  expect(followSession().drawing).toBe(false);
});

test("joins again after a lost connection and follows the same presenter", () => {
  followPriya();
  lastStream().lose();
  expect(isFollowing()).toBe(false);
  vi.advanceTimersByTime(3000);
  expect(streams).toHaveLength(2);
  lastStream().receive(peopleMessage(PRIYA));
  expect(lastStream().sent).toEqual([{ op: "follow" }]);
});

test("does not join again after the Mac refused it", () => {
  lastStream().lose("not in this chat");
  vi.advanceTimersByTime(10_000);
  expect(streams).toHaveLength(1);
});

test("tells the Mac this window is there only while presenting or following", () => {
  vi.advanceTimersByTime(60_000);
  expect(lastStream().sent).toEqual([]);
  followPriya();
  vi.advanceTimersByTime(15_000);
  expect(lastStream().sent).toEqual([{ op: "alive" }]);
});

test("passes on only pointers for the page shown", () => {
  const got = vi.fn();
  const stop = onPointers(got);
  followPriya();
  lastStream().receive({ page_number: 9, pointers: [{ from: PRIYA, cursor: null }] });
  expect(got).not.toHaveBeenCalled();
  lastStream().receive({ page_number: 1, pointers: [{ from: PRIYA, cursor: null }] });
  expect(got).toHaveBeenCalledOnce();
  stop();
});

test("leaves the session of a chat that ended", () => {
  followPriya();
  leaveEndedChat();
  expect(followSession()).toMatchObject({ chat: null, people: [] });
  expect(streams[0].ended).toBe(true);
});
