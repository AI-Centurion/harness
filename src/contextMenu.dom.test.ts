import { afterEach, beforeEach, expect, test } from "vitest";
import { allowNativeMenu, blockDefaultContextMenu } from "./contextMenu";

let remove: () => void;
beforeEach(() => {
  remove = blockDefaultContextMenu();
});
afterEach(() => {
  remove();
  document.body.innerHTML = "";
  document.getSelection()?.removeAllRanges();
});

const add = (html: string) => {
  document.body.innerHTML = html;
  return document.body.firstElementChild!;
};
// True when the default menu was left alone.
const allowed = (target: EventTarget) => target.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, cancelable: true }));
const select = (node: Node) => {
  const range = document.createRange();
  range.selectNodeContents(node);
  document.getSelection()!.addRange(range);
};

test("a plain element has its menu blocked", () => {
  expect(allowed(add("<div>text</div>"))).toBe(false);
});

test("an input, a textarea and a contenteditable element keep the menu", () => {
  expect(allowed(add("<input />"))).toBe(true);
  expect(allowed(add("<textarea></textarea>"))).toBe(true);
  expect(allowed(add("<div contenteditable>x</div>"))).toBe(true);
  expect(allowed(add('<div contenteditable="true">x</div>'))).toBe(true);
});

test("a child of a contenteditable element and its text keep the menu", () => {
  const div = add("<div contenteditable><b>x</b></div>");
  expect(allowed(div.querySelector("b")!)).toBe(true);
  expect(allowed(div.querySelector("b")!.firstChild!)).toBe(true);
});

test('contenteditable="false" is blocked', () => {
  expect(allowed(add('<div contenteditable="false">x</div>'))).toBe(false);
});

test("selected text keeps the menu", () => {
  const p = add("<p>hello</p>");
  select(p.firstChild!);
  expect(allowed(p)).toBe(true);
});

test("a collapsed selection is blocked", () => {
  const p = add("<p>hello</p>");
  const range = document.createRange();
  range.setStart(p.firstChild!, 2);
  document.getSelection()!.addRange(range);
  expect(allowed(p)).toBe(false);
});

test("a selection whose text is empty is blocked", () => {
  const empty = { isCollapsed: false, toString: () => "" } as Selection;
  expect(allowNativeMenu(add("<p>x</p>"), empty)).toBe(false);
});

test("a missing target and a missing selection are blocked", () => {
  expect(allowNativeMenu(null, null)).toBe(false);
  expect(allowNativeMenu(window, null)).toBe(false);
});

test("after the cleanup the menu is no longer blocked", () => {
  const div = add("<div>x</div>");
  remove();
  expect(allowed(div)).toBe(true);
});
