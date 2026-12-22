import { Terminal, type ITerminalOptions } from "@xterm/xterm";
import { FitAddon } from "@xterm/addon-fit";
import "@xterm/xterm/css/xterm.css";
import { addressLinks } from "./addressLinks";
import { connectPhoneKeyboard } from "./phoneKeyboard";
import { scrollByTouch } from "./touchScroll";

const TERMINAL_OPTIONS: ITerminalOptions = {
  fontFamily: 'ui-monospace, Menlo, monospace',
  fontSize: 12,
  // tmux keeps the scrollback; 0 also stops the fit addon reserving a scrollbar's width on the right.
  scrollback: 0,
  theme: {
    background: "#1c1c1e",
    foreground: "#e7e5e4",
    cursor: "#60a5fa",
    selectionBackground: "#1e3a5f",
  },
};

/**
 * xterm sends Shift+Enter as a bare CR, same as Enter; ESC CR is what Claude Code takes as a new line.
 * shortcut: programs other than Claude Code see Alt+Enter, until xterm supports the kitty keyboard protocol.
 */
function sendShiftEnterAsNewLine(term: Terminal) {
  term.attachCustomKeyEventHandler((e) => {
    if (e.key !== "Enter" || !e.shiftKey || e.ctrlKey || e.altKey || e.metaKey || e.isComposing) return true;
    if (e.type === "keydown") term.input("\x1b\r");
    return false;
  });
}

/** Keeps `term` the size that fits `el`; returns what stops it. */
function fitToBox(el: HTMLElement, term: Terminal, fitAddon: FitAddon) {
  const refit = () => {
    const size = el.offsetWidth > 0 && fitAddon.proposeDimensions();
    if (size) term.resize(size.cols, size.rows);
  };
  const observer = new ResizeObserver(refit);
  observer.observe(el);
  return () => observer.disconnect();
}

/** `onLink` gets the http(s) address of a link clicked in it: a printed one or an OSC 8 hyperlink. */
export function mountTerminal(el: HTMLElement, onLink: (url: string) => void) {
  // xterm drops OSC 8 links that are not http(s) before calling `linkHandler`, since allowNonHttpProtocols is off.
  const term = new Terminal({ ...TERMINAL_OPTIONS, linkHandler: { activate: (_e, url) => term.hasSelection() || onLink(url) } });
  term.registerLinkProvider(addressLinks(term, onLink));
  const fitAddon = new FitAddon();
  term.loadAddon(fitAddon);
  term.open(el);
  sendShiftEnterAsNewLine(term);
  const listeners = new AbortController();
  scrollByTouch(el, term, listeners.signal);
  if (matchMedia("(pointer: coarse)").matches) connectPhoneKeyboard(el, term, listeners.signal);
  const stopFitting = fitToBox(el, term, fitAddon);
  return {
    term,
    dispose: () => {
      stopFitting();
      listeners.abort();
      term.dispose();
    },
  };
}
