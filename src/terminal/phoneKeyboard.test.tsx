import { fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { openTerminal, setPointer, typed } from "./terminal.helpers";

let restorePointer = () => {};
beforeEach(() => void (restorePointer = setPointer("coarse")));
afterEach(() => restorePointer());

type Opened = Awaited<ReturnType<typeof openTerminal>>;

// The keyboard changes the textarea to `text`, as edit `inputType`; says whether xterm's own input listener was reached.
function edit({ textarea }: Opened, text: string, inputType = "insertText") {
  const reached = vi.fn();
  textarea.addEventListener("input", reached);
  textarea.value = text;
  fireEvent(textarea, new InputEvent("input", { inputType, bubbles: true }));
  textarea.removeEventListener("input", reached);
  return reached.mock.calls.length > 0;
}

const reaches = ({ textarea }: Opened, event: Event) => {
  const reached = vi.fn();
  textarea.addEventListener(event.type, reached);
  fireEvent(textarea, event);
  textarea.removeEventListener(event.type, reached);
  return reached.mock.calls.length > 0;
};

test("the keyboard may correct and suggest", async () => {
  const t = await openTerminal();
  expect(t.textarea.getAttribute("autocorrect")).toBe("on");
  expect(t.textarea.getAttribute("spellcheck")).toBe("true");
  expect(t.textarea.getAttribute("autocapitalize")).toBe("off");
});

test("a desktop keyboard keeps xterm's own handling", async () => {
  restorePointer();
  const t = await openTerminal();
  expect(t.textarea.getAttribute("autocorrect")).toBe("off");
  expect(edit(t, "a")).toBe(true);
  expect(typed()).toEqual([]);
});

test("each edit sends a backspace per character that changed, then the new text", async () => {
  const t = await openTerminal();
  expect(edit(t, "teh")).toBe(false);
  expect(edit(t, "the ")).toBe(false);
  edit(t, "the ");
  edit(t, "th");
  expect(typed()).toEqual(["teh", "\x7f\x7fhe ", "\x7f\x7f"]);
});

test("a line break in the text is sent as Enter, and starts the line afresh", async () => {
  const t = await openTerminal();
  edit(t, "ls\n");
  expect(typed()).toEqual(["ls\x1b[1;5F\r"]);
  expect(t.textarea.value).toBe("");
  edit(t, "a");
  expect(typed().at(-1)).toBe("a");
});

test.each(["insertFromPaste", "insertFromDrop"])("%s stays xterm's, and later edits count from it", async (inputType) => {
  const t = await openTerminal();
  expect(edit(t, "pasted", inputType)).toBe(true);
  expect(typed()).toEqual([]);
  edit(t, "pasted!");
  expect(typed()).toEqual(["!"]);
});

test("backspace on an empty line is sent, as no input event follows it", async () => {
  const t = await openTerminal();
  const press = (inputType: string) => fireEvent(t.textarea, new InputEvent("beforeinput", { inputType, bubbles: true }));
  press("insertText");
  expect(typed()).toEqual([]);
  press("deleteContentBackward");
  expect(typed()).toEqual(["\x7f"]);
  edit(t, "a");
  press("deleteContentBackward");
  expect(typed()).toEqual(["\x7f", "a"]);
});

test.each(["keydown", "keypress"])("%s of a key that types text does not reach xterm", async (type) => {
  const t = await openTerminal();
  const key = (init: KeyboardEventInit) => reaches(t, new KeyboardEvent(type, { bubbles: true, ...init }));
  expect(key({ key: "a", keyCode: 65 })).toBe(false);
  expect(key({ key: "😀" })).toBe(false);
  expect(key({ key: "Process", keyCode: 229 })).toBe(false);
  expect(key({ key: "Unidentified" })).toBe(false);
  expect(key({ key: "Shift", keyCode: 16 })).toBe(true);
  expect(key({ key: "c", ctrlKey: true })).toBe(true);
  expect(key({ key: "c", altKey: true })).toBe(true);
  expect(key({ key: "c", metaKey: true })).toBe(true);
});

test("compositions do not reach xterm", async () => {
  const t = await openTerminal();
  for (const type of ["compositionstart", "compositionupdate", "compositionend"]) expect(reaches(t, new CompositionEvent(type, { bubbles: true })), type).toBe(false);
});

test("a key sent past the textarea starts its line afresh; plain text does not", async () => {
  const t = await openTerminal();
  edit(t, "abc");
  t.term.input("x");
  expect(t.textarea.value).toBe("abc");
  t.term.input("\x1b[A");
  expect(t.textarea.value).toBe("");
  edit(t, "abd");
  expect(typed().at(-1)).toBe("abd");
  t.term.input("\x7f");
  expect(t.textarea.value).toBe("");
});

test("a control key empties the textarea before anything has been typed", async () => {
  const t = await openTerminal();
  edit(t, "pasted", "insertFromPaste");
  t.term.input("\x1b[A");
  expect(t.textarea.value).toBe("");
});

test("the text's own backspaces leave the textarea alone", async () => {
  const t = await openTerminal();
  edit(t, "abc");
  edit(t, "ab");
  expect(t.textarea.value).toBe("ab");
  // Sending is over: the next control key does empty it.
  t.term.input("\x03");
  expect(t.textarea.value).toBe("");
});

test("while a word is being composed only Enter empties the textarea", async () => {
  const t = await openTerminal();
  const compose = (type: string) => fireEvent(t.textarea, new CompositionEvent(type, { bubbles: true }));
  for (const type of ["compositionstart", "compositionupdate"]) {
    compose(type);
    edit(t, "word");
    t.term.input("\x1b[I");
    expect(t.textarea.value, type).toBe("word");
  }
  t.term.input("\r");
  expect(t.textarea.value).toBe("");
  edit(t, "word");
  compose("compositionend");
  t.term.input("\x1b[I");
  expect(t.textarea.value).toBe("");
});

test("leaving the terminal ends a composition", async () => {
  const t = await openTerminal();
  fireEvent(t.textarea, new CompositionEvent("compositionstart", { bubbles: true }));
  fireEvent.blur(t.textarea);
  edit(t, "word");
  t.term.input("\x1b[I");
  expect(t.textarea.value).toBe("");
});

test("a closed terminal leaves the keyboard's events alone", async () => {
  const t = await openTerminal();
  const { host } = t;
  t.unmount();
  for (const event of [new KeyboardEvent("keydown", { key: "a" }), new CompositionEvent("compositionstart"), new InputEvent("input", { inputType: "insertText" })]) {
    const stop = vi.spyOn(event, "stopPropagation");
    fireEvent(host, event);
    expect(stop, event.type).not.toHaveBeenCalled();
  }
  const signals = vi.spyOn(HTMLTextAreaElement.prototype, "addEventListener");
  const next = await openTerminal();
  const blur = signals.mock.calls.filter(([type], i) => type === "blur" && signals.mock.contexts[i] === next.textarea).flatMap((c) => (c[2] as AddEventListenerOptions | undefined)?.signal ?? []);
  signals.mockRestore();
  expect(blur.map((s) => s.aborted)).toEqual([false]);
  next.unmount();
  expect(blur.map((s) => s.aborted)).toEqual([true]);
});
