// Dictation into a message box, in the Mac app only: the app records the microphone and turns speech into text on this
// Mac (src-tauri/src/dictation.rs), and the words go into the draft as the user talks. Nothing is sent; the user reads
// the draft, edits it and sends it as usual. macOS asks for the microphone the first time (src-tauri/Info.plist gives
// the reason it shows).
import { type ComponentProps, type RefObject, useEffect, useRef, useState } from "react";
import { MicIcon } from "./icons";
import { Channel, invoke, isRemote } from "./transport";
import { usePhone } from "./util";

// What a session reports (dictation.rs `Event`): `text` is everything heard so far, the words still being recognised
// included; `error` is a code in ERRORS or macOS's own description; nothing follows `ended`.
type Event = { kind: "started" } | { kind: "text"; text: string } | { kind: "error"; error: string } | { kind: "ended" };

// The app sets this before the page loads, where the Mac has dictation: macOS 26 or newer.
declare global {
  interface Window {
    __HARNESS_DICTATION__?: boolean;
  }
}
const supported = () => window.__HARNESS_DICTATION__ === true;

// Each session's id, so ending one never ends a session another field started since.
let sessions = 0;

const ERRORS: Record<string, string> = {
  "not-allowed": "Dictation is not allowed. Allow Harness to use the microphone in System Settings › Privacy & Security › Microphone, then try again.",
  "audio-capture": "Dictation found no microphone.",
  "language-not-supported": `Dictation does not know this Mac's language (${navigator.language}).`,
};
// How long a session may listen without a result before it counts as hearing nothing. An app without microphone access
// can get silent audio and no error, which would look like listening.
export const SILENCE_MS = 8000;
export const HEARD_NOTHING = "Dictation heard nothing. Harness may not have access to the microphone: check System Settings › Privacy & Security › Microphone.";
export const dictationError = (error: string) => ERRORS[error] ?? `Dictation stopped: ${error}.`;

// `said` put between the text before and after the caret, with a space where it would touch a word.
export function splice(before: string, said: string, after: string) {
  if (!said) return before + after;
  const lead = before && !/\s$/.test(before) ? " " : "";
  const trail = after && !/^\s/.test(after) ? " " : "";
  return before + lead + said + trail + after;
}

type Field = HTMLTextAreaElement | HTMLInputElement;

// Dictation into the draft `text` of the field `box`, at its caret. Each report replaces the words heard so far in
// this session. Errors go to `onError` (null clears it when listening starts).
// `cancel` stops and drops what is still to come: call it on sending and on typing. Changing `agent`, unmounting, or
// the window taking the phone layout cancels too.
export function useDictation(box: RefObject<Field | null>, text: string, setText: (text: string) => void, onError: (error: string | null) => void, agent?: string) {
  const phone = usePhone();
  const available = !isRemote && !phone && supported();
  const [listening, setListening] = useState(false);
  const session = useRef<number | null>(null);
  const silenceTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const latest = useRef({ text, setText, onError });
  latest.current = { text, setText, onError };

  // The session is over for this field: what it still reports is dropped.
  const forget = () => {
    clearTimeout(silenceTimer.current);
    session.current = null;
    setListening(false);
  };
  const finish = (id: number, keep: boolean) => void invoke("dictation_finish", { id, keep }).catch(() => {});
  const cancel = () => {
    const id = session.current;
    if (id === null) return;
    forget();
    finish(id, false);
  };
  useEffect(() => cancel, [agent, available]);

  function start() {
    cancel();
    const id = ++sessions;
    const { text } = latest.current;
    const before = text.slice(0, box.current?.selectionStart ?? text.length);
    const after = text.slice(box.current?.selectionEnd ?? text.length);
    const hearNothing = () => {
      latest.current.onError(HEARD_NOTHING);
      cancel();
    };
    const events = new Channel<Event>();
    events.onmessage = (e) => {
      if (session.current !== id) return;
      clearTimeout(silenceTimer.current);
      // Red only once the microphone is on: macOS may first ask for it, or download the language.
      if (e.kind === "started") {
        setListening(true);
        silenceTimer.current = setTimeout(hearNothing, SILENCE_MS);
      } else if (e.kind === "text") latest.current.setText(splice(before, e.text.trim(), after));
      else if (e.kind === "error") latest.current.onError(dictationError(e.error));
      else forget();
    };
    latest.current.onError(null);
    session.current = id;
    invoke("dictation_start", { id, language: navigator.language, events }).catch((e) => {
      if (session.current !== id) return;
      latest.current.onError(`Dictation did not start: ${String(e)}`);
      forget();
    });
  }

  // The second click: the words still being recognised arrive, and are kept, before it ends.
  function stop() {
    setListening(false);
    if (session.current !== null) finish(session.current, true);
  }

  return { available, listening, toggle: () => (listening ? stop() : start()), cancel };
}

// The microphone beside a message box: starts and stops dictation. None on the phone page, for a guest, or on a Mac
// without dictation.
export function MicButton({ dictation, disabled }: { dictation: ReturnType<typeof useDictation>; disabled?: boolean }) {
  if (!dictation.available) return null;
  const label = dictation.listening ? "Stop dictating" : "Dictate";
  return (
    <button type="button" className={dictation.listening ? "close mic listening" : "close mic"} aria-pressed={dictation.listening} aria-label={label} title={label} disabled={disabled} onClick={dictation.toggle}>
      <MicIcon />
    </button>
  );
}

type TextareaProps = Omit<ComponentProps<"textarea">, "value" | "onChange" | "ref">;

// A multi-line field with the microphone in its top right corner and its own line for dictation errors under it.
// `box`, when given, is the field's ref, for code that needs the field too (pasted images). Typing, and the field
// turning read-only or disabled (sending), stops dictation.
export function DictatedTextarea({ value, onValue, box, ...props }: TextareaProps & { value: string; onValue: (text: string) => void; box?: RefObject<HTMLTextAreaElement | null> }) {
  const own = useRef<HTMLTextAreaElement>(null);
  const field = box ?? own;
  const [error, setError] = useState<string | null>(null);
  const dictation = useDictation(field, value, onValue, setError);
  const off = !!props.readOnly || !!props.disabled;
  useEffect(() => {
    if (off) dictation.cancel();
  }, [off]);
  return (
    <>
      <div className={dictation.available ? "dictation with-mic" : "dictation"}>
        <textarea
          ref={field}
          {...props}
          value={value}
          onChange={(e) => {
            dictation.cancel();
            onValue(e.target.value);
          }}
        />
        <MicButton dictation={dictation} disabled={off} />
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
