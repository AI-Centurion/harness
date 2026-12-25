import { afterEach, beforeEach, expect, test } from "vitest";
import { elementNamed, pointOf, positionAt } from "./anchors";
import { layOut } from "./follow.helpers";
import { applyDetails, detailsStates } from "./openDetails";
import { applyScroll, scrollStates } from "./scroll";

const find = (selector: string) => document.querySelector<HTMLElement>(selector)!;
let log: HTMLElement;

beforeEach(() => {
  document.body.innerHTML = `
    <nav class="sidebar"><button>Settings</button></nav>
    <div class="log"><div data-anchor="one"><p>First</p></div><div data-anchor="two"><p>Second</p><button>Copy</button><button>Copy</button></div></div>
    <details><summary>Fold</summary></details>`;
  log = find(".log");
  Object.defineProperties(log, { scrollHeight: { value: 1000, configurable: true }, clientHeight: { value: 200, configurable: true } });
});
afterEach(() => (document.body.innerHTML = ""));

const layOutLog = (width = 400) => {
  const [one, two] = [find("[data-anchor=one]"), find("[data-anchor=two]")];
  layOut([log, 100, 0, width, 200], [one, 100, 0, width, 50], [two, 100, 70, width, 100]);
  return { one, two };
};

test("finds the same thing in a window of another size", () => {
  layOutLog();
  const position = positionAt(300, 95)!;
  expect(position).toMatchObject({ x: 0.5, y: 0.25 });
  const { two } = layOutLog(200);
  expect(pointOf(position)).toEqual({ x: 200, y: 95, element: two });
});

test("tells apart controls with the same label", () => {
  layOutLog();
  const [, second] = document.querySelectorAll("[data-anchor=two] button");
  layOut([second, 0, 0, 10, 10]);
  expect(elementNamed(positionAt(5, 5)!.anchor)).toBe(second);
});

test("names a point between two rows by the row next to it, not by the list", () => {
  const { one } = layOutLog();
  const position = positionAt(300, 54)!;
  expect(elementNamed(position.anchor)).toBe(one);
  expect(position.y).toBeGreaterThan(1);
});

test("marks what is in the sidebar as the owner's only", () => {
  layOut([find(".sidebar button"), 0, 0, 100, 20]);
  expect(positionAt(5, 5)).toMatchObject({ project: "" });
});

test("has no position for a row that is not there", () => {
  layOutLog();
  const position = positionAt(300, 95)!;
  find("[data-anchor=two]").remove();
  expect(pointOf(position)).toBeNull();
});

test("scrolls a list to the presenter's top row", () => {
  layOutLog();
  log.scrollTop = 300;
  const states = Object.fromEntries(scrollStates().map(([key, s]) => [key, s.value]));
  const one = find("[data-anchor=one]");
  layOut([log, 0, 0, 400, 200], [one, 0, 150, 400, 50]);
  log.scrollTop = 100;
  applyScroll(states);
  expect(log.scrollTop).toBe(250);
});

test("follows a list to its end and top, and by its share when the row is missing", () => {
  layOutLog();
  const stateAt = (top: number) => ((log.scrollTop = top), Object.fromEntries(scrollStates().map(([key, s]) => [key, s.value])));
  const [atEnd, atTop, between] = [stateAt(800), stateAt(0), stateAt(400)];
  applyScroll(atEnd);
  expect(log.scrollTop).toBe(800);
  applyScroll(atTop);
  expect(log.scrollTop).toBe(0);
  find("[data-anchor=one]").remove();
  applyScroll(between);
  expect(log.scrollTop).toBe(400);
});

test("opens and closes the folds the presenter has open", () => {
  const fold = find("details") as HTMLDetailsElement;
  fold.innerHTML = "<summary data-anchor='fold'>Fold</summary>";
  fold.open = true;
  const [[key, { value }]] = detailsStates();
  applyDetails({ [key]: [] });
  expect(fold.open).toBe(false);
  applyDetails({ [key]: value });
  expect(fold.open).toBe(true);
});
