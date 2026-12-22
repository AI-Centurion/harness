import { act, render } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { FitAddon } from "@xterm/addon-fit";
import { Terminal, type IBufferRange, type ILink } from "@xterm/xterm";
import type { ComponentProps } from "react";
import { vi } from "vitest";
import { SessionTerminal } from "../terminal";

// The real xterm, watched: each spy calls through, and says which terminal was opened and what it was given.
const opened = vi.spyOn(Terminal.prototype, "open");
const linkProviders = vi.spyOn(Terminal.prototype, "registerLinkProvider");
const keyHandlers = vi.spyOn(Terminal.prototype, "attachCustomKeyEventHandler");
// jsdom lays nothing out, so xterm's fit addon would never have a size to propose.
export const proposeDimensions = vi.spyOn(FitAddon.prototype, "proposeDimensions").mockReturnValue(undefined);

type Props = ComponentProps<typeof SessionTerminal>;

/** The arguments of each call of back-end command `command` so far. */
export const callsOf = (command: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === command).map(([, args]) => args as Record<string, unknown>);

/** Everything typed into the terminal so far, one entry per write. */
export const typed = () => callsOf("write_terminal").map((args) => args.data);

/** Lets promises settle, and React show what they changed. */
export const settle = () => act(async () => {});

/** Makes the screen a phone's (`coarse`) or a desktop's for the terminals opened next. */
export function setPointer(pointer: "coarse" | "fine") {
  const matchMedia = window.matchMedia;
  window.matchMedia = (query) => Object.defineProperty(matchMedia.call(window, query), "matches", { value: query === `(pointer: ${pointer})` });
  return () => void (window.matchMedia = matchMedia);
}

/** A shown terminal on tmux session `work`, opened, with the calls that opened it left out of `callsOf`. */
export async function openTerminal(props: Partial<Props> = {}) {
  const onLink = vi.fn<(url: string) => void>();
  const all: Props = { tmuxSession: "work", shown: true, onLink, ...props };
  const page = render(<SessionTerminal {...all} />);
  await settle();
  const term = opened.mock.contexts.at(-1) as Terminal;
  const host = page.container.querySelector<HTMLElement>(".term")!;
  vi.mocked(invoke).mockClear();
  return {
    ...page,
    term,
    host,
    textarea: term.textarea!,
    onLink,
    keyHandler: keyHandlers.mock.calls.at(-1)![0],
    show: (text: string) => new Promise<void>((done) => term.write(text, done)),
    linksOn: (row: number) => {
      let links: ILink[] | undefined;
      linkProviders.mock.calls.at(-1)![0].provideLinks(row, (found) => (links = found));
      return links;
    },
    update: (changed: Partial<Props>) => page.rerender(<SessionTerminal {...all} {...changed} />),
  };
}

export const range = (startX: number, startY: number, endX: number, endY: number): IBufferRange => ({ start: { x: startX, y: startY }, end: { x: endX, y: endY } });
