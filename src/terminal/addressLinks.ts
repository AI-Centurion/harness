import type { IBuffer, ILink, ILinkProvider, Terminal } from "@xterm/xterm";

/** The first and last row, counted from 0, of the line that `row` is on, which can wrap over several rows. */
function findLineRows(buffer: IBuffer, row: number) {
  let first = row;
  while (first > 0 && buffer.getLine(first)?.isWrapped) first--;
  let last = row;
  while (buffer.getLine(last + 1)?.isWrapped) last++;
  return { first, last };
}

function readRows(buffer: IBuffer, first: number, last: number) {
  let text = "";
  for (let row = first; row <= last; row++) text += buffer.getLine(row)?.translateToString(row === last) ?? "";
  return text;
}

/** The addresses on row `y`, counted from 1, without the punctuation that ends a sentence after them. */
function findAddresses(term: Terminal, y: number) {
  const buffer = term.buffer.active;
  const { first, last } = findLineRows(buffer, y - 1);
  const positionOf = (offset: number) => ({ x: (offset % term.cols) + 1, y: first + Math.floor(offset / term.cols) + 1 });
  return [...readRows(buffer, first, last).matchAll(/https?:\/\/[^\s"'<>`]+/g)]
    .map((match) => {
      const url = match[0].replace(/[.,;:!?)\]]+$/, "");
      return { url, range: { start: positionOf(match.index), end: positionOf(match.index + url.length - 1) } };
    })
    .filter(({ range }) => range.start.y <= y && range.end.y >= y);
}

/**
 * The http(s) addresses printed in a terminal as clickable links, also one that wraps onto the next lines.
 * A click that ends a drag-selection is not taken as a click on the link.
 * shortcut: counts one cell per character, so a wide character (CJK, some emoji) earlier on the line shifts the
 * underline off the address; map through the line's cells if that shows up.
 */
export function addressLinks(term: Terminal, open: (url: string) => void): ILinkProvider {
  return {
    provideLinks(y, callback) {
      const links: ILink[] = findAddresses(term, y).map(({ url, range }) => ({ range, text: url, activate: () => term.hasSelection() || open(url) }));
      callback(links.length ? links : undefined);
    },
  };
}
