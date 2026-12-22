import { expect, test, vi } from "vitest";
import { openTerminal, range } from "./terminal.helpers";

const click = new MouseEvent("click");

test("a printed address is a link, without the punctuation after it", async () => {
  const t = await openTerminal();
  await t.show("See https://a.example/x?y=1).");
  expect(t.linksOn(1)).toEqual([{ range: range(5, 1, 27, 1), text: "https://a.example/x?y=1", activate: expect.any(Function) }]);
});

test("each address on a row is a link, http and https, ended by a quote or a bracket", async () => {
  const t = await openTerminal();
  await t.show(`"http://a.example" <https://b.example/c>`);
  expect(t.linksOn(1)!.map((l) => [l.text, l.range])).toEqual([
    ["http://a.example", range(2, 1, 17, 1)],
    ["https://b.example/c", range(21, 1, 39, 1)],
  ]);
});

test("a row with no address has no links", async () => {
  const t = await openTerminal();
  await t.show("ftp://a.example is no web address");
  expect(t.linksOn(1)).toBeUndefined();
  expect(t.linksOn(9)).toBeUndefined();
  expect(t.linksOn(0)).toBeUndefined(); // above the first row
});

test("an address that wraps is one link from every row it is on", async () => {
  const t = await openTerminal();
  const url = `https://a.example/${"p".repeat(160)}`;
  await t.show(`first row\r\n${"-".repeat(70)}${url} end\r\nlast row`);
  const link = { text: url, range: range(71, 2, 8, 5) };
  for (const row of [2, 3, 4, 5]) expect(t.linksOn(row), `row ${row}`).toEqual([{ ...link, activate: expect.any(Function) }]);
  expect(t.linksOn(1)).toBeUndefined();
  expect(t.linksOn(6)).toBeUndefined();
});

test("an address that fills its row ends in the last column", async () => {
  const t = await openTerminal();
  const url = `https://a.example/${"p".repeat(62)}`;
  await t.show(`${url} more`);
  expect(t.linksOn(1)).toMatchObject([{ text: url, range: range(1, 1, 80, 1) }]);
});

test("a wrapped line gives a row only the addresses on that row", async () => {
  const t = await openTerminal();
  await t.show(`https://a.example ${"-".repeat(62)}https://b.example`);
  expect(t.linksOn(1)!.map((l) => l.text)).toEqual(["https://a.example"]);
  expect(t.linksOn(2)!.map((l) => l.text)).toEqual(["https://b.example"]);
});

test("a line whose start has scrolled away counts from the top row", async () => {
  const t = await openTerminal();
  await t.show(`${"-".repeat(80 * 24)}https://b.example${"\r\n"}`);
  // 24 rows: the wrapped line's first two rows are gone, and what is left of it starts on row 1.
  expect(t.linksOn(23)).toMatchObject([{ text: "https://b.example", range: range(1, 23, 17, 23) }]);
  expect(t.linksOn(1)).toBeUndefined();
});

test("an address that wraps from the top row is one link too", async () => {
  const t = await openTerminal();
  const url = `https://a.example/${"p".repeat(160)}`;
  await t.show(url);
  for (const row of [1, 2, 3]) expect(t.linksOn(row), `row ${row}`).toMatchObject([{ text: url, range: range(1, 1, 18, 3) }]);
});

test("a new line under an address that fills its row is no part of it", async () => {
  const t = await openTerminal();
  const url = `https://a.example/${"p".repeat(62)}`;
  await t.show(`${url}\r\nnext\r\nlast`);
  expect(t.linksOn(1)).toMatchObject([{ text: url, range: range(1, 1, 80, 1) }]);
  expect(t.linksOn(2)).toBeUndefined();
  expect(t.linksOn(3)).toBeUndefined();
});

test("the top row does not continue the bottom one", async () => {
  const t = await openTerminal();
  // The top row is the rest of a line whose start has scrolled away; the bottom row is an address that fills it.
  await t.show(`${"-".repeat(80 * 24)}\r\nhttps://a.example/${"p".repeat(62)}`);
  expect(t.linksOn(1)).toBeUndefined();
});

test("a row cleared at its end still counts as a whole row", async () => {
  const t = await openTerminal();
  await t.show(`${"-".repeat(80)}https://b.example\x1b[A\x1b[41G\x1b[K`);
  expect(t.linksOn(2)).toMatchObject([{ text: "https://b.example", range: range(1, 2, 17, 2) }]);
});

test("a row the terminal no longer has gives no links", async () => {
  const t = await openTerminal();
  const getLine = vi.spyOn(Object.getPrototypeOf(t.term.buffer.active), "getLine").mockReturnValue(undefined);
  expect(t.linksOn(9)).toBeUndefined();
  getLine.mockRestore();
});

test("a click opens the address, but not the click that ends a selection", async () => {
  const t = await openTerminal();
  await t.show("https://a.example");
  const link = t.linksOn(1)![0];
  t.term.select(0, 0, 5);
  link.activate(click, link.text);
  expect(t.onLink).not.toHaveBeenCalled();
  t.term.clearSelection();
  link.activate(click, link.text);
  expect(t.onLink.mock.calls).toEqual([["https://a.example"]]);
});

test("a hyperlink the program marks opens the same way, with the handler of the last render", async () => {
  const t = await openTerminal();
  await t.show("some text");
  const opened: string[] = [];
  t.update({ onLink: (url) => opened.push(url) });
  const { activate } = t.term.options.linkHandler!;
  t.term.select(0, 0, 4);
  activate(click, "https://a.example", range(1, 1, 4, 1));
  expect(opened).toEqual([]);
  t.term.clearSelection();
  activate(click, "https://a.example", range(1, 1, 4, 1));
  expect(opened).toEqual(["https://a.example"]);
  expect(t.onLink).not.toHaveBeenCalled();
});
