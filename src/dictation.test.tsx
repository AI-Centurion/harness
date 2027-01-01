// Dictation (dictation.tsx) in the agent's message box and the chat's, with a fake of the Mac app's dictation: the
// words land in the draft at the caret, a second click stops listening, nothing is sent, and the button is missing on
// the phone layout and on a Mac without dictation.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { useRef, useState } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SharedChat, type SharedChatState } from "./chat";
import { DictatedTextarea, dictationError, HEARD_NOTHING, MicButton, SILENCE_MS, splice, useDictation } from "./dictation";
import { LogView } from "./log";
import { CHATS, OWNER_ME } from "./mock/shared";
import { MeContext } from "./sharing";
import { allSpeech, installSpeech, lastSpeech as last, speech, withSpeech } from "./test/speech";
import { phoneLayout } from "./util";

// Answers `transcript_log` with a transcript with no lines, and every other command with nothing.
const answer = async (cmd: string) => (cmd === "transcript_log" ? { entries: [], start: 0, end: 0 } : undefined);

let removeSpeech: () => void;
beforeEach(() => {
  localStorage.clear();
  removeSpeech = installSpeech();
  vi.mocked(invoke).mockImplementation(withSpeech(answer));
});
afterEach(() => {
  vi.useRealTimers();
  removeSpeech();
});

const settle = () => act(async () => {});
const mic = () => screen.queryByRole("button", { name: /^(Dictate|Stop dictating)$/ }) as HTMLButtonElement | null;
const sent = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "send_to_pane" || c === "post_chat");
const agentPage = (id = "s1") => <LogView sessionId={id} transcript={id} agent={{ name: "Fix it", working: false, pane: "%7" }} />;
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
  expect(r.language).toBe(navigator.language);
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
  expect(mic()!.getAttribute("aria-label")).toBe("Stop dictating");
  r.say("hello");
  expect(agentBox().value).toBe("hello");
  r.say(" hello there how ");
  expect(agentBox().value).toBe("hello there how");
  fireEvent.click(mic()!);
  expect(r.stopped).toBe(true);
  expect(mic()!.getAttribute("aria-label")).toBe("Dictate");
  // The words still being recognised arrive after the click, and are kept.
  r.say("hello there how are you");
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
  last().say("crash");
  expect(agentBox().value).toBe("fix the crash now");
});

test("sending stops dictation, and words that arrive after it are dropped", async () => {
  await agent();
  fireEvent.click(mic()!);
  const r = last();
  r.say("run the tests");
  fireEvent.keyDown(agentBox(), { key: "Enter" });
  await settle();
  expect(r.aborted).toBe(true);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "send_to_pane").map(([, a]) => a)).toEqual([{ pane: "%7", text: "run the tests" }]);
  r.say("run the tests again");
  expect(agentBox().value).toBe("");
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
});

test("typing in the box stops dictation", async () => {
  await agent();
  fireEvent.click(mic()!);
  const r = last();
  r.say("hello");
  fireEvent.change(agentBox(), { target: { value: "hello!" } });
  expect(r.aborted).toBe(true);
  r.say("hello world");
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
  expect(allSpeech()).toHaveLength(2);
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
});

test("listening ends by itself when the session ends, as when another field starts one", async () => {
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

test("dictation that will not start shows why and does not listen", async () => {
  speech.failStart = true;
  await agent();
  fireEvent.click(mic()!);
  await settle();
  expect(screen.getByRole("alert").textContent).toBe("Dictation did not start: no microphone service");
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
  // The field holds no session any more: typing ends none.
  fireEvent.change(agentBox(), { target: { value: "typed" } });
  expect(last().aborted).toBe(false);
});

test("a start refused after the field moved on to a new session says nothing", async () => {
  await agent();
  let refuse!: (why: string) => void;
  vi.mocked(invoke).mockImplementationOnce((() => new Promise((_, reject) => (refuse = reject))) as typeof invoke);
  fireEvent.click(mic()!);
  fireEvent.click(mic()!);
  await act(async () => refuse("too late"));
  expect(screen.queryByRole("alert")).toBeNull();
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
});

test("the button turns red only once the microphone is on, and silence counts from then", async () => {
  speech.quietStart = true;
  await agent();
  vi.useFakeTimers();
  fireEvent.click(mic()!);
  expect(mic()!.getAttribute("aria-pressed")).toBe("false");
  // macOS may be asking for the microphone, or downloading the language.
  act(() => vi.advanceTimersByTime(SILENCE_MS * 2));
  expect(screen.queryByRole("alert")).toBeNull();
  last().start();
  expect(mic()!.getAttribute("aria-pressed")).toBe("true");
  act(() => vi.advanceTimersByTime(SILENCE_MS));
  expect(screen.getByRole("alert").textContent).toBe(HEARD_NOTHING);
});

test("ending a session names it, so a session another field started since is left alone", async () => {
  await agent();
  fireEvent.click(mic()!);
  fireEvent.click(mic()!);
  fireEvent.click(mic()!);
  const finishes = vi.mocked(invoke).mock.calls.filter(([c]) => c === "dictation_finish").map(([, a]) => a as { id: number; keep: boolean });
  const starts = vi.mocked(invoke).mock.calls.filter(([c]) => c === "dictation_start").map(([, a]) => (a as { id: number }).id);
  expect(starts[1]).not.toBe(starts[0]);
  // The second click keeps the words still to come; the third drops them and starts anew.
  expect(finishes).toEqual([{ id: starts[0], keep: true }, { id: starts[0], keep: false }]);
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
  last().say("hello");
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
  expect(dictationError("not-allowed")).toMatch(/System Settings › Privacy & Security › Microphone/);
  expect(dictationError("audio-capture")).toBe("Dictation found no microphone.");
  expect(dictationError("language-not-supported")).toBe(`Dictation does not know this Mac's language (${navigator.language}).`);
  expect(dictationError("The model could not load")).toBe("Dictation stopped: The model could not load.");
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

test("the button is missing on a Mac without dictation", async () => {
  removeSpeech();
  await agent();
  expect(mic()).toBeNull();
});

test("the button is off while a message is sending", async () => {
  let release!: () => void;
  vi.mocked(invoke).mockImplementation(withSpeech(async (cmd) => (cmd === "send_to_pane" ? new Promise<void>((r) => (release = r)) : answer(cmd))));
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
  last().say("this down");
  expect(screen.getByRole("status").textContent).toBe("note this down");
});

// The Queue jump chat, open under the queue.
function chat() {
  const info = CHATS[0].info;
  const shared = { list: { chats: [info], sharing: true }, current: info, chat: { chat: info, messages: CHATS[0].messages, invites: [], votes: [] }, fold: { open: true, toggle: () => {}, show: () => {} }, slack: { threads: [], current: null, messages: [] }, comments: { threads: [], current: null, comments: [] }, inbox: { conversations: [], tabs: [], current: null, messages: [] }, chatsOn: true, reload: () => {}, unreadBy: {} } as unknown as SharedChatState;
  return render(
    <MeContext.Provider value={OWNER_ME}>
      <SharedChat shared={shared} projects={[]} slackProjects={[]} onProject={() => {}} />
    </MeContext.Provider>,
  );
}
const chatBox = () => screen.getByRole("textbox", { name: "Message" }) as HTMLInputElement;

test("the words land in the chat's draft, and only Send posts them", async () => {
  chat();
  fireEvent.click(mic()!);
  const r = last();
  r.say("ship it");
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
  r.say("a");
  expect(note().value).toBe("a note");
  fireEvent.change(note(), { target: { value: "typed" } });
  expect(r.aborted).toBe(true);
  expect(note().value).toBe("typed");
});

test("a dictated field reads the caret from the ref it is given", () => {
  render(<Dictated withBox />);
  note().setSelectionRange(0, 0);
  fireEvent.click(mic()!);
  last().say("first");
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
  last().fail("audio-capture");
  expect(screen.getByRole("alert").textContent).toBe("Dictation found no microphone.");
  last().end();
  fireEvent.click(mic()!);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("a dictated field has no mic, and no room kept for one, on a Mac without dictation", () => {
  removeSpeech();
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
