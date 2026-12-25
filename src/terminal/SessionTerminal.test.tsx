import { act, fireEvent, render, screen } from "@testing-library/react";
import { createRoot } from "react-dom/client";
import { Terminal } from "@xterm/xterm";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { MAX_IMAGES } from "../images";
import { SessionTerminal } from "../terminal";
import { callsOf, openTerminal, settle, typed } from "./terminal.helpers";

const opened = vi.spyOn(Terminal.prototype, "open");
const UUID = /^[0-9a-f-]{36}$/;
type Output = { onmessage: (bytes: ArrayBuffer) => void };

// What each back-end command answers; a command left out answers nothing.
let answers: Record<string, () => unknown> = {};
beforeEach(() => {
  answers = {};
  vi.mocked(invoke).mockImplementation(async (command: string) => answers[command]?.());
});
const refuse = (reason: string) => () => {
  throw reason;
};

const mount = async (props: Partial<Parameters<typeof SessionTerminal>[0]> = {}) => {
  const page = render(<SessionTerminal shown onLink={() => {}} {...props} />);
  await settle();
  return page;
};
const bytes = (text: string) => new TextEncoder().encode(text).buffer as ArrayBuffer;
const firstRow = (t: Awaited<ReturnType<typeof openTerminal>>) => t.term.buffer.active.getLine(0)!.translateToString(true);

test("it opens the tmux session under a new id, then sends its size again", async () => {
  await mount({ tmuxSession: "work" });
  const [opened] = callsOf("open_terminal");
  expect(opened).toEqual({ id: expect.stringMatching(UUID), session: "work", rows: 24, cols: 80, onOutput: expect.any(Object) });
  expect(callsOf("resize_terminal")).toEqual([{ id: opened.id, rows: 24, cols: 80 }]);
});

test("the setup opens Claude Code, told what is missing", async () => {
  await mount({ setup: ["git", "gh"] });
  expect(callsOf("open_setup_terminal")).toEqual([{ missing: ["git", "gh"], rows: 24, cols: 80, onOutput: expect.any(Object) }]);
  expect(callsOf("resize_terminal")).toEqual([{ id: "setup", rows: 24, cols: 80 }]);
  expect(callsOf("open_terminal")).toEqual([]);
});

test("the setup's GitHub step opens the gh login", async () => {
  await mount({ setup: "gh" });
  expect(callsOf("open_gh_login")).toEqual([{ rows: 24, cols: 80, onOutput: expect.any(Object) }]);
  expect(callsOf("open_setup_terminal")).toEqual([]);
});

test("the token step opens claude setup-token", async () => {
  await mount({ setup: "claude-token" });
  expect(callsOf("open_claude_setup_token")).toEqual([{ rows: 24, cols: 80, onOutput: expect.any(Object) }]);
  expect(callsOf("open_setup_terminal")).toEqual([]);
});

test("a terminal that does not open says why, and is not resized", async () => {
  answers.open_terminal = refuse("no such session");
  const { container } = await mount({ tmuxSession: "work" });
  expect(container.querySelector("p.error")!.textContent).toBe("no such session");
  expect(callsOf("resize_terminal")).toEqual([]);
});

test("a failed first resize or write is shown; a later failed resize is not", async () => {
  answers.resize_terminal = refuse("resize failed");
  const { container, unmount } = await mount({ tmuxSession: "work" });
  expect(container.querySelector("p.error")!.textContent).toBe("resize failed");
  unmount();
  answers = {};
  const t = await openTerminal();
  answers = { resize_terminal: refuse("resize failed"), write_terminal: refuse("write failed") };
  t.term.resize(90, 20);
  await settle();
  expect(callsOf("resize_terminal")).toMatchObject([{ rows: 20, cols: 90 }]);
  expect(t.container.querySelector("p.error")).toBeNull();
  t.term.input("a");
  await settle();
  expect(t.container.querySelector("p.error")!.textContent).toBe("write failed");
});

test("output is shown until the terminal closes, and an empty chunk is the program's exit", async () => {
  let output!: Output;
  vi.mocked(invoke).mockImplementation(async (command: string, args) => void (command === "open_terminal" && (output = (args as unknown as { onOutput: Output }).onOutput)));
  const onExit = vi.fn();
  const t = await openTerminal({ onExit });
  output.onmessage(bytes("hello"));
  await t.show("");
  expect(firstRow(t)).toBe("hello");
  expect(onExit).not.toHaveBeenCalled();
  output.onmessage(bytes(""));
  expect(onExit).toHaveBeenCalledOnce();
  const write = vi.spyOn(t.term, "write");
  t.unmount();
  output.onmessage(bytes("late"));
  output.onmessage(bytes(""));
  expect(write).not.toHaveBeenCalled();
  expect(onExit).toHaveBeenCalledOnce();
});

test("an exit nobody asked about is ignored", async () => {
  let output!: Output;
  vi.mocked(invoke).mockImplementation(async (command: string, args) => void (command === "open_terminal" && (output = (args as unknown as { onOutput: Output }).onOutput)));
  await openTerminal();
  expect(() => output.onmessage(bytes(""))).not.toThrow();
});

test("Enter scrolls Claude Code to the bottom first, but not the setup's shell", async () => {
  const work = await openTerminal();
  work.term.input("hi\r");
  expect(callsOf("write_terminal")).toEqual([{ id: expect.stringMatching(UUID), data: "hi\x1b[1;5F\r" }]);
  work.unmount();
  const setup = await openTerminal({ setup: [] });
  setup.term.input("hi\r");
  expect(callsOf("write_terminal")).toEqual([{ id: "setup", data: "hi\r" }]);
});

test("closing it closes the back end's terminal, whatever that answers, and stops listening", async () => {
  const t = await openTerminal();
  t.term.input("a");
  const [{ id }] = callsOf("write_terminal");
  const image = pasteOf(png());
  answers.close_terminal = refuse("already gone");
  t.unmount();
  await settle();
  expect(callsOf("close_terminal")).toEqual([{ id }]);
  fireEvent(t.host, image);
  await settle();
  expect(image.defaultPrevented).toBe(false);
  expect(callsOf("save_attachment")).toEqual([]);
});

test("another tmux session gets a terminal of its own", async () => {
  const t = await openTerminal();
  t.update({ tmuxSession: "other" });
  await settle();
  expect(callsOf("close_terminal")).toHaveLength(1);
  expect(callsOf("open_terminal")).toMatchObject([{ session: "other" }]);
  t.update({ tmuxSession: "other", onLink: () => {} });
  expect(callsOf("open_terminal")).toHaveLength(1);
});

test("it takes the focus when shown, and is hidden otherwise", async () => {
  const t = await openTerminal({ shown: false });
  const pane = t.container.querySelector<HTMLElement>(".pane")!;
  expect(pane.hidden).toBe(true);
  expect(document.activeElement).not.toBe(t.textarea);
  t.update({ shown: true });
  expect(pane.hidden).toBe(false);
  expect(document.activeElement).toBe(t.textarea);
});

test("the key bar has the keys a phone lacks, in order", async () => {
  await openTerminal();
  const buttons = [...screen.getByRole("toolbar", { name: "Terminal keys" }).querySelectorAll("button")];
  expect(buttons.map((b) => [b.textContent, b.getAttribute("aria-label"), b.className])).toEqual([
    ["Esc", "Escape", ""],
    ["Tab", "Tab", ""],
    ["⇧Tab", "Shift+Tab", ""],
    ["", "Add image", ""],
    ["←", "Left", "arrow"],
    ["↑", "Up", "arrow"],
    ["↓", "Down", "arrow"],
    ["→", "Right", "arrow"],
    ["^C", "Ctrl+C", "danger"],
  ]);
});

const KEYS = ["Escape", "Tab", "Shift+Tab", "Left", "Up", "Down", "Right", "Ctrl+C"];
const pressAll = () => KEYS.forEach((name) => fireEvent.click(screen.getByRole("button", { name })));

test("each key sends its bytes and leaves the focus alone", async () => {
  await openTerminal();
  pressAll();
  expect(typed()).toEqual(["\x1b", "\t", "\x1b[Z", "\x1b[D", "\x1b[A", "\x1b[B", "\x1b[C", "\x03"]);
  // fireEvent returns false when the default, moving the focus, was prevented.
  for (const name of KEYS) expect(fireEvent.mouseDown(screen.getByRole("button", { name })), name).toBe(false);
});

test("arrows follow the program's cursor key mode", async () => {
  const t = await openTerminal();
  await t.show("\x1b[?1h");
  pressAll();
  expect(typed()).toEqual(["\x1b", "\t", "\x1b[Z", "\x1bOD", "\x1bOA", "\x1bOB", "\x1bOC", "\x03"]);
});

const png = (name = "cat.png") => new File([new Uint8Array([1, 2, 3])], name, { type: "image/png" });
const pasteOf = (...files: File[]) => Object.assign(new Event("paste", { bubbles: true, cancelable: true }), { clipboardData: { files, getData: () => "text" } });
const note = (container: HTMLElement) => container.querySelector(".term-note");

test("Add image opens the file picker, for several images", async () => {
  const t = await openTerminal();
  const input = t.container.querySelector<HTMLInputElement>("input[type=file]")!;
  expect([input.accept, input.multiple, input.hidden]).toEqual(["image/*", true, true]);
  const click = vi.spyOn(input, "click").mockImplementation(() => {});
  fireEvent.click(screen.getByRole("button", { name: "Add image" }));
  expect(click).toHaveBeenCalledOnce();
});

test("picked images are saved and their paths typed, up to the most a message carries", async () => {
  let saved = 0;
  answers.save_attachment = () => `/tmp/${++saved}.png`;
  const t = await openTerminal();
  expect(note(t.container)).toBeNull();
  const input = t.container.querySelector<HTMLInputElement>("input[type=file]")!;
  const files = Array.from({ length: MAX_IMAGES + 1 }, (_, i) => png(`${i + 1}.png`));
  const reset = vi.fn();
  Object.defineProperty(input, "files", { value: files });
  Object.defineProperty(input, "value", { set: reset, get: () => "" });
  t.textarea.blur();
  fireEvent(input, new Event("change", { bubbles: true }));
  expect(reset.mock.calls).toContainEqual([""]);
  expect(document.activeElement).toBe(t.textarea);
  await vi.waitFor(() => expect(note(t.container)!.textContent).toBe(`Added ${MAX_IMAGES}.png; send your message to include it.`));
  expect(typed()).toEqual(files.slice(0, MAX_IMAGES).flatMap((_, i) => [`/tmp/${i + 1}.png`, " "]));
});

test("a picker closed without a file adds nothing", async () => {
  const t = await openTerminal();
  const input = t.container.querySelector<HTMLInputElement>("input[type=file]")!;
  Object.defineProperty(input, "files", { value: null });
  fireEvent(input, new Event("change", { bubbles: true }));
  await settle();
  expect(note(t.container)).toBeNull();
});

test("only the images of a paste are added, and xterm does not paste its text", async () => {
  answers.save_attachment = () => "/tmp/cat.png";
  const t = await openTerminal();
  const event = pasteOf(new File(["hi"], "notes.txt", { type: "text/plain" }), png());
  const stop = vi.spyOn(event, "stopPropagation");
  fireEvent(t.textarea, event);
  expect(event.defaultPrevented).toBe(true);
  expect(stop).toHaveBeenCalled();
  expect(note(t.container)!.textContent).toBe("Uploading cat.png…");
  await vi.waitFor(() => expect(note(t.container)!.textContent).toBe("Added cat.png; send your message to include it."));
  expect(note(t.container)!.className).toBe("term-note muted");
  expect(note(t.container)!.getAttribute("role")).toBe("status");
  expect(typed()).toEqual(["/tmp/cat.png", " "]);
});

test("a paste without images is left to xterm", async () => {
  const t = await openTerminal();
  for (const clipboardData of [null, { files: [] }, { files: [new File(["hi"], "notes.txt", { type: "text/plain" })] }]) {
    const event = Object.assign(new Event("paste", { cancelable: true }), { clipboardData });
    fireEvent(t.host, event);
    expect(event.defaultPrevented).toBe(false);
  }
  expect(note(t.container)).toBeNull();
});

test("several images say how far they are, and the first that fails stops the rest", async () => {
  const saves: { resolve: (path: string) => void; reject: (reason: string) => void }[] = [];
  answers.save_attachment = () => new Promise((resolve, reject) => saves.push({ resolve, reject }));
  const t = await openTerminal();
  fireEvent(t.host, pasteOf(png("a.png"), png(""), png("c.png")));
  expect(note(t.container)!.textContent).toBe("Uploading a.png (1 of 3)…");
  await vi.waitFor(() => expect(saves).toHaveLength(1));
  saves[0].resolve("/tmp/a.png");
  await vi.waitFor(() => expect(note(t.container)!.textContent).toBe("Uploading the pasted image (2 of 3)…"));
  await vi.waitFor(() => expect(saves).toHaveLength(2));
  saves[1].reject("disk full");
  await vi.waitFor(() => expect(note(t.container)!.textContent).toBe("Not added: the pasted image: disk full"));
  expect(note(t.container)!.className).toBe("term-note error");
  expect(note(t.container)!.getAttribute("role")).toBe("alert");
  await settle();
  expect(saves).toHaveLength(2);
  expect(typed()).toEqual(["/tmp/a.png", " "]);
});

test("images whose terminal has closed are all saved, but typed nowhere", async () => {
  const saves: ((path: string) => void)[] = [];
  answers.save_attachment = () => new Promise<string>((resolve) => saves.push(resolve));
  const t = await openTerminal();
  fireEvent(t.host, pasteOf(png("a.png"), png("b.png")));
  await vi.waitFor(() => expect(saves).toHaveLength(1));
  t.unmount();
  saves[0]("/tmp/a.png");
  await vi.waitFor(() => expect(saves).toHaveLength(2));
  saves[1]("/tmp/b.png");
  await settle();
  expect(typed()).toEqual([]);
});

test("a key pressed before the terminal is made does nothing", async () => {
  // Outside act, React runs the effect that makes the terminal a task after the page shows the key bar.
  const env = globalThis as { IS_REACT_ACT_ENVIRONMENT?: boolean };
  const wasAct = env.IS_REACT_ACT_ENVIRONMENT;
  env.IS_REACT_ACT_ENVIRONMENT = false;
  const errors: unknown[] = [];
  const onError = (e: ErrorEvent) => (errors.push(e.error), e.preventDefault());
  window.addEventListener("error", onError);
  const host = document.body.appendChild(document.createElement("div"));
  const root = createRoot(host);
  const made = opened.mock.calls.length;
  let madeAtClick = -1;
  const clicked = new Promise<void>((done) => {
    const watch = new MutationObserver(() => {
      const escape = host.querySelector<HTMLButtonElement>('[aria-label="Escape"]');
      if (!escape) return;
      watch.disconnect();
      madeAtClick = opened.mock.calls.length - made;
      escape.click();
      done();
    });
    watch.observe(host, { childList: true, subtree: true });
  });
  root.render(<SessionTerminal tmuxSession="work" shown onLink={() => {}} />);
  await clicked;
  await new Promise((r) => setTimeout(r, 10));
  window.removeEventListener("error", onError);
  env.IS_REACT_ACT_ENVIRONMENT = wasAct;
  expect(madeAtClick).toBe(0);
  expect(errors).toEqual([]);
  expect(typed()).toEqual([]);
  await act(async () => root.unmount());
  host.remove();
});
