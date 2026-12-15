// A fake WebKit speech recognition for tests of fields that take dictation (dictation.tsx): `say` hands the field the
// words heard so far.
import { act } from "@testing-library/react";
import { screen } from "@testing-library/react";

class FakeSpeech {
  static all: FakeSpeech[] = [];
  continuous = false;
  interimResults = false;
  lang = "";
  onresult: ((e: { results: { 0: { transcript: string }; length: number }[] }) => void) | null = null;
  onerror = null;
  onend = null;
  onstart: (() => void) | null = null;
  onaudiostart = null;
  aborted = false;
  constructor() {
    FakeSpeech.all.push(this);
  }
  start() {
    this.onstart?.();
  }
  stop() {}
  abort() {
    this.aborted = true;
  }
  say(words: string) {
    act(() => this.onresult?.({ results: [{ 0: { transcript: words }, length: 1 }] }));
  }
}

type Engines = { webkitSpeechRecognition?: unknown };

// Puts the fake in the window, so the app shows its mics; call the returned function to take it out again.
export function installSpeech() {
  FakeSpeech.all = [];
  (window as unknown as Engines).webkitSpeechRecognition = FakeSpeech;
  return () => delete (window as unknown as Engines).webkitSpeechRecognition;
}

export const lastSpeech = () => FakeSpeech.all[FakeSpeech.all.length - 1];

// The mic of the field `field`: the one beside it in its DictatedTextarea.
export const micOf = (field: HTMLElement) => field.parentElement!.querySelector<HTMLButtonElement>("button.mic");

// Clicks the field's mic and says `words`; the field then holds them.
export function dictateInto(field: HTMLElement, words: string) {
  const mic = micOf(field);
  if (!mic) throw new Error(`No mic beside ${field.getAttribute("aria-label") ?? field.id}`);
  act(() => mic.click());
  lastSpeech().say(words);
  return screen;
}
