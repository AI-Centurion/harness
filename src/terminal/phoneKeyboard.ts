import type { Terminal } from "@xterm/xterm";

const isTextKey = (e: KeyboardEvent) => e.keyCode === 229 || e.key === "Unidentified" || (/^.$/u.test(e.key) && !e.ctrlKey && !e.altKey && !e.metaKey);

/** What to type to turn `before` into `after`: a backspace per character from the first change on, then the new text. */
function findEditKeystrokes(before: string, after: string) {
  let same = 0;
  while (same < before.length && before[same] === after[same]) same++;
  return "\x7f".repeat(before.length - same) + after.slice(same);
}

/**
 * A phone keyboard edits xterm's hidden textarea as a document: Gboard types each word as a composition, reopens the
 * last word to backspace into it, and replaces it to autocorrect; iOS rewrites "  " to ". ". xterm assumes the text
 * only grows, so it resends or loses text and the line drifts from what the keyboard shows. On a touch screen the
 * textarea is the line instead: each change to it goes to the terminal as a backspace per character from the first
 * change on, then the new text. xterm never sees a key that types text, even one with a real key code (iOS letters,
 * Gboard's space, a paired keyboard), since it would send the character itself and the correction would be lost.
 * Keys that do not type text (Enter, Backspace, arrows, Ctrl) and paste stay xterm's. A desktop keyboard keeps xterm's.
 */
class PhoneKeyboard {
  private line = ""; // the textarea's text as the terminal has it
  private composing = false;
  private sending = false;

  constructor(
    private term: Terminal,
    private textarea: HTMLTextAreaElement,
  ) {}

  private send(data: string) {
    this.sending = true;
    this.term.input(data);
    this.sending = false;
  }

  trackComposition(e: Event) {
    e.stopPropagation();
    this.composing = e.type !== "compositionend";
  }

  endComposition() {
    this.composing = false;
  }

  /** Backspace on an empty textarea changes nothing, so no input event follows. */
  sendBackspaceWhenEmpty(e: InputEvent) {
    if (!this.textarea.value && e.inputType === "deleteContentBackward") this.send("\x7f");
  }

  sendEdit(e: InputEvent) {
    const after = this.textarea.value;
    if (!/Paste|Drop/.test(e.inputType)) {
      e.stopPropagation();
      const keystrokes = findEditKeystrokes(this.line, after);
      if (keystrokes) this.send(keystrokes.replace(/\n/g, "\r"));
    }
    this.line = this.textarea.value; // "" if a line break just reset it
  }

  /**
   * Enter, Backspace, a key bar key or a line break leaves the terminal's line out of step with the textarea, so both
   * start afresh. Not while a word is being composed: xterm's replies to the program (cursor position, focus and mouse
   * reports) come through here too, and emptying the textarea under a composition can make the keyboard resend the
   * whole word.
   */
  emptyLineAfterControlKey(data: string) {
    // oxlint-disable-next-line no-control-regex -- finds the bytes that control keys send.
    if (!/[\0-\x1f\x7f]/.test(data)) return;
    if (data.includes("\r") || (!this.sending && !this.composing)) this.textarea.value = this.line = "";
  }
}

/** Makes the textarea of `term`, opened in `el`, the line a phone's keyboard edits, until `signal` aborts. */
export function connectPhoneKeyboard(el: HTMLElement, term: Terminal, signal: AbortSignal) {
  const textarea = term.textarea!;
  // Corrections and suggestions on; capitals stay off, since a command, a path or a "y" should not start with one.
  textarea.setAttribute("autocorrect", "on");
  textarea.setAttribute("spellcheck", "true");
  const keyboard = new PhoneKeyboard(term, textarea);
  // Before xterm's own listeners, which are on the textarea.
  const beforeXterm = { capture: true, signal };
  for (const type of ["compositionstart", "compositionupdate", "compositionend"]) el.addEventListener(type, (e) => keyboard.trackComposition(e), beforeXterm);
  for (const type of ["keydown", "keypress"] as const) el.addEventListener(type, (e) => isTextKey(e) && e.stopPropagation(), beforeXterm);
  textarea.addEventListener("blur", () => keyboard.endComposition(), { signal });
  el.addEventListener("beforeinput", (e) => keyboard.sendBackspaceWhenEmpty(e), beforeXterm);
  el.addEventListener("input", (e) => keyboard.sendEdit(e as InputEvent), beforeXterm);
  term.onData((data) => keyboard.emptyLineAfterControlKey(data));
}
