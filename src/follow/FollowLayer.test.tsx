import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import { positionAt } from "./anchors";
import { FollowLayer } from "./FollowLayer";
import { layOut, lastStream, PAGE, peopleMessage, PRIYA, streams, viewMessage, WILL } from "./follow.helpers";
import { LINE_MS } from "./pointers";
import { leaveEndedChat, setOpenChat } from "./session";
import { startFollow } from "./start";

vi.mock("../transport/followStream", () => import("./follow.helpers"));

const clicked = vi.fn();
const typed = vi.fn();

beforeAll(startFollow);
beforeEach(() => {
  vi.useFakeTimers({ toFake: ["setInterval", "clearInterval", "setTimeout", "clearTimeout", "Date"] });
  setOpenChat(4);
  render(
    <>
      <main data-anchor="page">
        <button onClick={clicked}>Merge</button>
      </main>
      <form data-follow-allowed>
        <input aria-label="Message" onKeyDown={typed} />
      </form>
      <FollowLayer />
    </>,
  );
  layOut([document.querySelector("main")!, 0, 0, 1000, 500]);
});
afterEach(() => {
  act(() => {
    leaveEndedChat();
    setOpenChat(null);
  });
  streams.length = 0;
  vi.clearAllMocks();
  vi.useRealTimers();
});

const receive = (...messages: Parameters<ReturnType<typeof lastStream>["receive"]>[0][]) => act(() => messages.forEach((m) => lastStream().receive(m)));
const followPriya = () => receive(peopleMessage(PRIYA, [WILL]), viewMessage(PAGE));
const present = () => receive(peopleMessage(WILL, [PRIYA]));
const pass = (ms: number) => act(() => vi.advanceTimersByTime(ms));
const press = (button: HTMLElement, x: number, y: number, to?: [number, number]) => {
  fireEvent.pointerDown(button, { clientX: x, clientY: y, button: 0, isPrimary: true });
  if (to) fireEvent.pointerMove(button, { clientX: to[0], clientY: to[1] });
  fireEvent.pointerUp(button);
  fireEvent.click(button);
};
const merge = () => screen.getByRole("button", { name: "Merge" });
const pointersSent = () => lastStream().sent.filter((m) => m.op === "pointer");
// jsdom has no popovers, so to it the layer never opens.
const inLayer = { hidden: true };
const click = (name: string) => fireEvent.click(screen.getByRole("button", { name, ...inLayer }));

test("shows nothing while nobody presents", () => {
  expect(document.querySelector(".follow-layer")).toBeNull();
});

test("shows a follower who presents, who follows, and the way out and back in", () => {
  followPriya();
  expect(screen.getByRole("status", inLayer).textContent).toBe("You are following Priya");
  click("Stop following");
  expect(lastStream().sent.at(-1)).toEqual({ op: "stop_following" });
  receive(peopleMessage(PRIYA));
  expect(screen.getByRole("status", inLayer).textContent).toBe("Priya is presenting");
  click("Rejoin");
  expect(lastStream().sent.at(-1)).toEqual({ op: "follow" });
});

test("offers Follow to someone who never followed the presenter", () => {
  receive(peopleMessage(PRIYA));
  expect(screen.getByRole("button", { name: "Follow", ...inLayer })).toBeTruthy();
});

test("a follower's press draws and does not click", () => {
  followPriya();
  press(merge(), 100, 100, [200, 150]);
  expect(clicked).not.toHaveBeenCalled();
  expect(document.querySelector(".drawn-line")!.getAttribute("points")).toBe("100,100 200,150");
  pass(100);
  const { lines } = pointersSent()[0] as { lines: { points: object[] }[] };
  expect(lines[0].points).toMatchObject([{ x: 0.1, y: 0.2 }, { x: 0.2, y: 0.3 }]);
  pass(1000);
  expect(pointersSent()).toHaveLength(1);
});

test("a click leaves a mark that fades and goes", () => {
  followPriya();
  press(merge(), 100, 100);
  const mark = () => document.querySelector<SVGElement>(".drawn-mark");
  expect(Number(mark()!.style.opacity)).toBeCloseTo(0.7);
  pass(LINE_MS - 500);
  expect(Number(mark()!.style.opacity)).toBeLessThan(0.3);
  pass(1000);
  expect(mark()).toBeNull();
});

test("a follower can type in the chat but nowhere else, nor use the app's shortcuts there", () => {
  followPriya();
  const message = screen.getByRole("textbox", { name: "Message" });
  expect(fireEvent.keyDown(message, { key: "a" })).toBe(true);
  expect(typed).toHaveBeenCalledOnce();
  expect(fireEvent.keyDown(message, { key: "n", metaKey: true })).toBe(false);
  expect(fireEvent.keyDown(merge(), { key: "Enter" })).toBe(false);
  expect(fireEvent.wheel(merge())).toBe(false);
  message.focus();
  merge().focus();
  expect(document.activeElement).not.toBe(merge());
});

test("the presenter's clicks work the app until drawing is on", () => {
  present();
  press(merge(), 100, 100);
  expect(clicked).toHaveBeenCalledOnce();
  click("Draw");
  press(merge(), 100, 100);
  expect(clicked).toHaveBeenCalledOnce();
  expect(document.querySelector(".drawn-mark")).toBeTruthy();
  click("Draw");
  press(merge(), 100, 100);
  expect(clicked).toHaveBeenCalledTimes(2);
  click("Stop presenting");
  expect(lastStream().sent.at(-1)).toEqual({ op: "stop_presenting" });
});

test("shows the others' cursors and lines, and hides a cursor whose place is not here", () => {
  followPriya();
  const cursor = positionAt(500, 250)!;
  receive({ page_number: 1, pointers: [{ from: PRIYA, cursor, lines: [{ id: 1, points: [cursor, positionAt(600, 250)!] }] }] });
  expect(document.querySelector<HTMLElement>(".person-cursor")!.style.transform).toBe("translate(500px, 250px)");
  expect(document.querySelector(".person-cursor")!.textContent).toBe("Priya");
  expect(document.querySelector(".drawn-line")!.getAttribute("points")).toBe("500,250 600,250");
  receive({ page_number: 1, pointers: [{ from: PRIYA, cursor: { ...cursor, anchor: "gone.0" } }] });
  expect(document.querySelector(".person-cursor")).toBeNull();
  receive({ page_number: 1, pointers: [{ from: PRIYA, cursor }] });
  receive({ hidden: true });
  expect(document.querySelector(".person-cursor, .drawn-line")).toBeNull();
});

test("sends the presenter's screen and cursor as they move, and nothing while they do not", () => {
  present();
  fireEvent.pointerMove(merge(), { clientX: 100, clientY: 100 });
  pass(100);
  expect(pointersSent()).toMatchObject([{ cursor: { x: 0.1, y: 0.2 } }]);
  const { length } = lastStream().sent;
  pass(5000);
  expect(lastStream().sent).toHaveLength(length);
});

test("moves into a dialog this person opens, which makes the page behind it dead", () => {
  present();
  const dialog = document.body.appendChild(document.createElement("dialog"));
  dialog.open = true;
  pass(250);
  expect(within(dialog).getByRole("button", { name: "Stop presenting", ...inLayer })).toBeTruthy();
  dialog.open = false;
  pass(250);
  expect(dialog.childElementCount).toBe(0);
  dialog.remove();
});

test("points go on the line of their sender and id: another id or another person's line of that id is a line of its own", () => {
  followPriya();
  const at = (x: number) => positionAt(x, 250)!;
  receive({ page_number: 1, pointers: [{ from: PRIYA, lines: [{ id: 1, points: [at(100), at(200)] }] }] });
  receive({ page_number: 1, pointers: [{ from: PRIYA, lines: [{ id: 2, points: [at(300), at(310)] }] }, { from: WILL, lines: [{ id: 1, points: [at(400), at(410)] }] }] });
  receive({ page_number: 1, pointers: [{ from: PRIYA, lines: [{ id: 1, points: [at(500)] }] }] });
  expect([...document.querySelectorAll(".drawn-line")].map((l) => l.getAttribute("points"))).toEqual(["100,250 200,250 500,250", "300,250 310,250", "400,250 410,250"]);
});
