// Dictation (dictation.tsx) in the agent's message box and the chat's, with a fake WebKit speech recognition: the
// words land in the draft at the caret, a second click stops listening, nothing is sent, and the button is missing on
// the phone layout and where there is no speech recognition.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRef, useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SharedChat, type SharedChatState } from "./chat";
import { DictatedTextarea, dictationError, HEARD_NOTHING, MicButton, SILENCE_MS, splice, useDictation } from "./dictation";
import { LogView } from "./log";
import { CHATS, OWNER_ME } from "./mock/shared";
import { MeContext } from "./sharing";
import { phoneLayout } from "./util";

globalThis.ResizeObserver ??= class {
  observe() {}
  unobserve() {}
  disconnect() {}
} as unknown as typeof ResizeObserver;

type Result = { isFinal: boolean; 0: { transcript: string }; length: number };

// One recognition started by a click; `say` delivers the results so far, each [words, final]. It reports starting
// at once, unless `quietStart` is set: then only `audioStart` does.
class FakeRecognition {
  static all: FakeRecognition[] = [];
  static failStart = false;
  static quietStart = false;
  continuous = false;
  interimResults = false;
  lang = "";
  onresult: ((e: { results: Result[] }) => void) | null = null;
  onerror: ((e: { error: string }) => void) | null = null;
  onend: (() => void) | null = null;
  onstart: (() => void) | null = null;
  onaudiostart: (() => void) | null = null;
  stopped = false;
  aborted = false;
  constructor() {
    FakeRecognition.all.push(this);
  }
  start() {
    if (FakeRecognition.failStart) throw new Error("InvalidStateError");
    if (!FakeRecognition.quietStart) this.onstart?.();
  }
  audioStart() {
    act(() => this.onaudiostart?.());
  }
  stop() {
    this.stopped = true;
  }
  abort() {
    this.aborted = true;
  }
  say(...parts: [string, boolean][]) {
    act(() => this.onresult?.({ results: parts.map(([transcript, isFinal]) => ({ isFinal, 0: { transcript }, length: 1 })) }));
  }
  fail(error: string) {
    act(() => this.onerror?.({ error }));
  }
  end() {
    act(() => this.onend?.());
  }
}
const last = () => FakeRecognition.all[FakeRecognition.all.length - 1];
type Engines = { webkitSpeechRecognition?: unknown; SpeechRecognition?: unknown };
const engines = window as unknown as Engines;

beforeEach(() => {
  localStorage.clear();
  FakeRecognition.all = [];
  FakeRecognition.failStart = false;
  FakeRecognition.quietStart = false;
  engines.webkitSpeechRecognition = FakeRecognition;
  vi.mocked(invoke).mockImplementation((async () => undefined) as typeof invoke);
});
afterEach(() => {
  vi.useRealTimers();
  delete engines.webkitSpeechRecognition;
  delete engines.SpeechRecognition;
});

const settle = () => act(async () => {});
const mic = () => screen.queryByRole("button", { name: /^(Dictate|Stop dictating)$/ }) as HTMLButtonElement | null;
const sent = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "send_to_pane" || c === "post_chat");
const agentPage = (id = "s1") => <LogView sessionId={id} transcript="" agent={{ name: "Fix it", working: false, pane: "%7" }} />;
const agentBox = () => screen.getByRole("textbox", { name: "Message to Fix it" }) as HTMLTextAreaElement;

async function agent(id = "s1") {
  const page = render(agentPage(id));
  await settle();
  return page;
}

test("the words land in the agent's draft as they are said, a second click stops listening, and nothing is sent", async () => {
  await agent();
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(mic()!);
  const r = last();
  expect([r.continuous, r.interimResults, r.lang]).toEqual([true, true, navigator.language]);
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
  expect(mic()!.getAttribute("aria-label")).toBe("Stop dictating");
  r.say(["hello", false]);
  expect(agentBox().value).toBe("hello");
  r.say(["hello there", true], [" how", false]);
  expect(agentBox().value).toBe("hello there how");
  fireEvent.click(mic()!);
  expect(r.stopped).toBe(true);
  expect(mic()!.getAttribute("aria-label")).toBe("Dictate");
  // The words still being recognised arrive after the click, and are kept.
  r.say(["hello there", true], ["how are you", true]);
  r.end();
  expect(agentBox().value).toBe("hello there how are you");
  await settle();
  expect(sent()).toEqual([]);
});

test("dictation goes in at the caret, replacing a selection, with spaces where it touches words", async () => {
  await agent();
  fireEvent.change(agentBox(), { target: { value: "fix the bug now" } });
  agentBox().setSelectionRange(8, 11);
  fireEvent.click(mic()!);
  last().say(["crash", true]);
  expect(agentBox().value).toBe("fix the crash now");
});

test("sending stops dictation, and words that arrive after it are dropped", async () => {
  await agent();
  fireEvent.click(mic()!);
  const r = last();
  r.say(["run the tests", true]);
  fireEvent.keyDown(agentBox(), { key: "Enter" });
  await settle();
  expect(r.aborted).toBe(true);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "send_to_pane").map(([, a]) => a)).toEqual([{ pane: "%7", text: "run the tests" }]);
  r.say(["run the tests", true], ["again", false]);
  expect(agentBox().value).toBe("");
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
});

test("typing in the box stops dictation", async () => {
  await agent();
  fireEvent.click(mic()!);
  const r = last();
  r.say(["hello", false]);
  fireEvent.change(agentBox(), { target: { value: "hello!" } });
  expect(r.aborted).toBe(true);
  r.say(["hello world", true]);
  expect(agentBox().value).toBe("hello!");
});

test("showing another agent, or leaving the page, stops dictation", async () => {
  const page = await agent("a");
  fireEvent.click(mic()!);
  const first = last();
  page.rerender(agentPage("b"));
  expect(first.aborted).toBe(true);
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(mic()!);
  const second = last();
  page.unmount();
  expect(second.aborted).toBe(true);
});

test("listening again before the last words arrive drops those words", async () => {
  await agent();
  fireEvent.click(mic()!);
  const first = last();
  fireEvent.click(mic()!);
  fireEvent.click(mic()!);
  expect(first.aborted).toBe(true);
  expect(FakeRecognition.all).toHaveLength(2);
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
});

test("listening ends by itself when speech recognition ends", async () => {
  await agent();
  fireEvent.click(mic()!);
  last().end();
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
});

test("a refused permission shows in the send-error line, and listening again clears it", async () => {
  await agent();
  fireEvent.click(mic()!);
  last().fail("not-allowed");
  expect(screen.getByRole("alert").textContent).toBe(dictationError("not-allowed"));
  last().end();
  fireEvent.click(mic()!);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("stopping by the app's own abort shows no error", async () => {
  await agent();
  fireEvent.click(mic()!);
  last().fail("aborted");
  expect(screen.queryByRole("alert")).toBeNull();
});

test("speech recognition that will not start shows why and does not listen", async () => {
  FakeRecognition.failStart = true;
  await agent();
  fireEvent.click(mic()!);
  expect(screen.getByRole("alert").textContent).toBe("Dictation did not start: Error: InvalidStateError");
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
});

test("the button turns red only once speech recognition says it has started", async () => {
  FakeRecognition.quietStart = true;
  await agent();
  fireEvent.click(mic()!);
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
  last().audioStart();
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
});

test("a session that hears nothing shows why and stops listening", async () => {
  await agent();
  vi.useFakeTimers();
  fireEvent.click(mic()!);
  const r = last();
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
  act(() => vi.advanceTimersByTime(SILENCE_MS - 1));
  expect(screen.queryByRole("alert")).toBeNull();
  act(() => vi.advanceTimersByTime(1));
  expect(screen.getByRole("alert").textContent).toBe(HEARD_NOTHING);
  expect(r.aborted).toBe(true);
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
});

test("a session that hears words, ends, or is cancelled raises no silence error later", async () => {
  await agent();
  vi.useFakeTimers();
  fireEvent.click(mic()!);
  last().say(["hello", false]);
  act(() => vi.advanceTimersByTime(SILENCE_MS));
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
  fireEvent.click(mic()!);
  fireEvent.click(mic()!);
  last().end();
  act(() => vi.advanceTimersByTime(SILENCE_MS));
  fireEvent.click(mic()!);
  fireEvent.change(agentBox(), { target: { value: "typed" } });
  act(() => vi.advanceTimersByTime(SILENCE_MS));
  expect(screen.queryByRole("alert")).toBeNull();
  expect(agentBox().value).toBe("typed");
});

test("each error has a plain message", () => {
  expect(dictationError("service-not-allowed")).toBe(dictationError("not-allowed"));
  expect(dictationError("not-allowed")).toMatch(/System Settings/);
  expect(dictationError("audio-capture")).toBe("Dictation found no microphone.");
  expect(dictationError("network")).toBe("Dictation could not reach speech recognition.");
  expect(dictationError("no-speech")).toBe("Dictation heard nothing and stopped.");
  expect(dictationError("language-not-supported")).toBe("Dictation stopped: language-not-supported.");
});

test("splice adds a space only where the words would touch", () => {
  expect(splice("", "hi", "")).toBe("hi");
  expect(splice("say", "hi", "there")).toBe("say hi there");
  expect(splice("say ", "hi", " there")).toBe("say hi there");
  expect(splice("say", "", "there")).toBe("saythere");
});

test("the button is missing on the phone layout, and goes when the window takes it", async () => {
  const desktop = phoneLayout.matches;
  const listeners: (() => void)[] = [];
  vi.spyOn(phoneLayout, "addEventListener").mockImplementation(((_: string, l: () => void) => listeners.push(l)) as never);
  try {
    await agent();
    fireEvent.click(mic()!);
    const r = last();
    Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
    act(() => listeners.forEach((l) => l()));
    expect(mic()).toBeNull();
    expect(r.aborted).toBe(true);
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
    vi.restoreAllMocks();
  }
});

test("the button is missing where there is no speech recognition, and uses the unprefixed one where there is", async () => {
  delete engines.webkitSpeechRecognition;
  const page = await agent();
  expect(mic()).toBeNull();
  page.unmount();
  engines.SpeechRecognition = FakeRecognition;
  await agent();
  fireEvent.click(mic()!);
  expect(FakeRecognition.all).toHaveLength(1);
});

test("the button is off while a message is sending", async () => {
  let release!: () => void;
  vi.mocked(invoke).mockImplementation((async (cmd: string) => (cmd === "send_to_pane" ? new Promise<void>((r) => (release = r)) : undefined)) as typeof invoke);
  await agent();
  fireEvent.change(agentBox(), { target: { value: "go" } });
  fireEvent.keyDown(agentBox(), { key: "Enter" });
  await settle();
  expect(mic()!.disabled).toBe(true);
  await act(async () => release());
  expect(mic()!.disabled).toBe(false);
});

test("with no field to read a caret from, the words go after the draft", () => {
  function Box() {
    const [text, setText] = useState("note");
    const dictation = useDictation(useRef(null), text, setText, () => {});
    return (
      <>
        <output>{text}</output>
        <MicButton dictation={dictation} />
      </>
    );
  }
  render(<Box />);
  fireEvent.click(mic()!);
  last().say(["this down", true]);
  expect(screen.getByRole("status").textContent).toBe("note this down");
});

// The Queue jump chat, open under the queue.
function chat() {
  const info = CHATS[0].info;
  const shared = { list: { chats: [info], sharing: true }, current: info, chat: { chat: info, messages: CHATS[0].messages, invites: [], votes: [] }, fold: { open: true, toggle: () => {} }, reload: () => {}, unreadBy: {} } as unknown as SharedChatState;
  return render(
    <MeContext.Provider value={OWNER_ME}>
      <SharedChat shared={shared} projects={[]} onProject={() => {}} />
    </MeContext.Provider>,
  );
}
const chatBox = () => screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;

test("the words land in the chat's draft, and only Send posts them", async () => {
  chat();
  fireEvent.click(mic()!);
  const r = last();
  r.say(["ship it", true]);
  expect(chatBox().value).toBe("ship it");
  expect(sent()).toEqual([]);
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await settle();
  expect(r.aborted).toBe(true);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "post_chat").map(([, a]) => a)).toEqual([{ chat: 1, text: "ship it" }]);
});

test("typing in the chat stops dictation, and its errors show in the chat's error line", async () => {
  chat();
  fireEvent.click(mic()!);
  last().fail("audio-capture");
  expect(screen.getByRole("alert").textContent).toBe("Dictation found no microphone.");
  const r = last();
  fireEvent.change(chatBox(), { target: { value: "typed" } });
  expect(r.aborted).toBe(true);
});

// DictatedTextarea, the multi-line field with its own mic and error line.
function Dictated({ readOnly = false, disabled = false, withBox = false }: { readOnly?: boolean; disabled?: boolean; withBox?: boolean }) {
  const [text, setText] = useState("note");
  const box = useRef<HTMLTextAreaElement>(null);
  return <DictatedTextarea aria-label="Note" value={text} onValue={setText} readOnly={readOnly} disabled={disabled} box={withBox ? box : undefined} />;
}
const note = () => screen.getByRole("textbox", { name: "Note" }) as HTMLTextAreaElement;

test("a dictated field gets the words at its caret, and typing in it stops dictation", () => {
  render(<Dictated />);
  expect(note().parentElement!.className).toBe("dictation with-mic");
  note().setSelectionRange(0, 0);
  fireEvent.click(mic()!);
  const r = last();
  r.say(["a", true]);
  expect(note().value).toBe("a note");
  fireEvent.change(note(), { target: { value: "typed" } });
  expect(r.aborted).toBe(true);
  expect(note().value).toBe("typed");
});

test("a dictated field reads the caret from the ref it is given", () => {
  render(<Dictated withBox />);
  note().setSelectionRange(0, 0);
  fireEvent.click(mic()!);
  last().say(["first", true]);
  expect(note().value).toBe("first note");
});

test("a dictated field turning read-only, as on sending, stops dictation and turns its mic off", () => {
  const page = render(<Dictated />);
  fireEvent.click(mic()!);
  const r = last();
  page.rerender(<Dictated readOnly />);
  expect(r.aborted).toBe(true);
  expect(mic()!.disabled).toBe(true);
  page.rerender(<Dictated />);
  expect(mic()!.disabled).toBe(false);
});

test("a dictated field shows dictation errors under it, and listening again clears them", () => {
  render(<Dictated />);
  fireEvent.click(mic()!);
  last().fail("network");
  expect(screen.getByRole("alert").textContent).toBe("Dictation could not reach speech recognition.");
  last().end();
  fireEvent.click(mic()!);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a dictated field has no mic, and no room kept for one, where there is no speech recognition", () => {
  delete engines.webkitSpeechRecognition;
  render(<Dictated />);
  expect(mic()).toBeNull();
  expect(note().parentElement!.className).toBe("dictation");
});

test("a dictated field turning disabled stops dictation and turns its mic off", () => {
  const page = render(<Dictated />);
  fireEvent.click(mic()!);
  const r = last();
  page.rerender(<Dictated disabled />);
  expect(r.aborted).toBe(true);
  expect(mic()!.disabled).toBe(true);
});
