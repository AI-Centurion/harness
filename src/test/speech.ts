// A fake of the Mac app's dictation for tests of fields that take dictation (dictation.tsx): it answers the two
// dictation commands, and `lastSpeech()` reports to the field what the app would, as `say` hands it the words heard so far.
import { act } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { vi } from "vitest";

type Reported = { kind: "started" } | { kind: "text"; text: string } | { kind: "error"; error: string } | { kind: "ended" };
type Start = { id: number; language: string; events: { onmessage: (e: Reported) => void } };
type Finish = { id: number; keep: boolean };
type Invoke = (cmd: string, args?: unknown) => Promise<unknown>;

// How the next sessions start: refused with an error, or without reporting that the microphone is on.
export const speech = { failStart: false, quietStart: false };

const calls = <T>(command: string) =>
  vi
    .mocked(invoke)
    .mock.calls.filter(([cmd]) => cmd === command)
    .map(([, args]) => args as T);

// One session a click on a mic started.
class FakeSession {
  constructor(private call: Start) {}
  private report(e: Reported) {
    act(() => this.call.events.onmessage(e));
  }
  get language() {
    return this.call.language;
  }
  // Whether the field ended it, keeping the words still to come (`stopped`) or dropping them (`aborted`).
  private finished(keep: boolean) {
    return calls<Finish>("dictation_finish").some((f) => f.id === this.call.id && f.keep === keep);
  }
  get stopped() {
    return this.finished(true);
  }
  get aborted() {
    return this.finished(false);
  }
  start() {
    this.report({ kind: "started" });
  }
  say(words: string) {
    this.report({ kind: "text", text: words });
  }
  fail(error: string) {
    this.report({ kind: "error", error });
  }
  end() {
    this.report({ kind: "ended" });
  }
}

// An `invoke` that answers the dictation commands as the app does, and every other command with `other`.
export function withSpeech(other: Invoke = async () => undefined) {
  return (async (cmd: string, args?: unknown) => {
    if (cmd !== "dictation_start") return other(cmd, args);
    if (speech.failStart) throw "no microphone service";
    if (!speech.quietStart) (args as Start).events.onmessage({ kind: "started" });
  }) as typeof invoke;
}


// Makes the page one in a Mac app with dictation, so it shows its mics; call the returned function to undo it.
export function installSpeech() {
  speech.failStart = speech.quietStart = false;
  window.__HARNESS_DICTATION__ = true;
  vi.mocked(invoke).mockImplementation(withSpeech());
  return () => delete window.__HARNESS_DICTATION__;
}

export const allSpeech = () => calls<Start>("dictation_start").map((call) => new FakeSession(call));
export const lastSpeech = () => allSpeech().at(-1)!;

// The mic of the field `field`: the one beside it in its DictatedTextarea.
export const micOf = (field: HTMLElement) => field.parentElement!.querySelector<HTMLButtonElement>("button.mic");

// Clicks the field's mic and says `words`; the field then holds them.
export function dictateInto(field: HTMLElement, words: string) {
  const mic = micOf(field);
  if (!mic) throw new Error(`No mic beside ${field.getAttribute("aria-label") ?? field.id}`);
  act(() => mic.click());
  // Reported here too, for a test that answers the commands itself.
  lastSpeech().start();
  lastSpeech().say(words);
}
