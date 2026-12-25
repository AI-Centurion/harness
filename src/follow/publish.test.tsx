import { act, render, renderHook } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { lastStream, PAGE, peopleMessage, PRIYA, streams, viewMessage, WILL } from "./follow.helpers";
import { presentThisScreen, sendView, setPage } from "./publish";
import { useFollowedSet, useFollowedState, useFollowedValue } from "./screenStates";
import { leaveEndedChat, setOpenChat } from "./session";

vi.mock("../transport/followStream", () => import("./follow.helpers"));

beforeEach(() => {
  setPage(PAGE);
  setOpenChat(4);
});
afterEach(() =>
  act(() => {
    leaveEndedChat();
    setOpenChat(null);
    streams.length = 0;
  }),
);

const views = () => lastStream().sent.map((m) => m.view as { page?: object; page_number: number; states: Record<string, unknown> });
const receive = (...messages: Parameters<ReturnType<typeof lastStream>["receive"]>[0][]) => act(() => messages.forEach((m) => lastStream().receive(m)));

function Menu({ name = "menu", open }: { name?: string; open: boolean }) {
  useFollowedValue(name, open, { ownerOnly: name === "sidebar" });
  return null;
}

test("sends the page once, then only what changed, and nothing while nothing did", () => {
  const { rerender } = render(<Menu open={false} />);
  presentThisScreen();
  expect(lastStream().sent[0].op).toBe("present");
  expect(views()[0]).toMatchObject({ page: PAGE, states: { menu: { value: { value: false } } } });
  sendView();
  expect(views()).toHaveLength(1);
  rerender(<Menu open />);
  sendView();
  expect(views()[1]).toEqual({ page_number: views()[0].page_number, states: { menu: { value: { value: true } } } });
  rerender(<></>);
  sendView();
  expect(views()[2].states).toEqual({ menu: { value: null } });
});

test("numbers each new page and sends its states again with it", () => {
  render(<Menu open />);
  presentThisScreen();
  setPage({ ...PAGE, brief: 7 });
  sendView();
  const [first, second] = views();
  expect(second.page_number).toBe(first.page_number + 1);
  expect(second).toMatchObject({ page: { brief: 7 }, states: { menu: { value: { value: true } } } });
});

test("marks the sidebar's states as the owner's only", () => {
  render(<Menu name="sidebar" open />);
  presentThisScreen();
  expect(views()[0].states.sidebar).toEqual({ value: { value: true }, project: "" });
});

test("shows the presenter's value while following and keeps it after", () => {
  const { result } = renderHook(() => useFollowedState("tab", "log"));
  receive(peopleMessage(PRIYA, [WILL]), viewMessage(PAGE, { tab: { value: "terminal" } }));
  expect(result.current[0]).toBe("terminal");
  receive(peopleMessage(null));
  expect(result.current[0]).toBe("terminal");
  act(() => result.current[1]("log"));
  expect(result.current[0]).toBe("log");
});

test("gives a saved value back when following ends", () => {
  const { result } = renderHook(() => useFollowedValue("fold", true));
  receive(peopleMessage(PRIYA, [WILL]), viewMessage(PAGE, { fold: { value: false } }));
  expect(result.current).toBe(false);
  receive(peopleMessage(null));
  expect(result.current).toBe(true);
});

test("ignores a value of another kind than its own", () => {
  const { result } = renderHook(() => useFollowedSet("open files", ["a"]));
  receive(peopleMessage(PRIYA, [WILL]), viewMessage(PAGE, { "open files": { value: "b" } }));
  expect([...result.current[0]]).toEqual(["a"]);
  receive(viewMessage(null, { "open files": { value: ["b", "c"] } }));
  expect([...result.current[0]]).toEqual(["b", "c"]);
  receive(peopleMessage(null));
  act(() => result.current[1]((s) => (s.delete("b"), s)));
  expect([...result.current[0]]).toEqual(["c"]);
});
