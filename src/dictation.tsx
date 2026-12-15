// Dictation into a message box, in the Mac app only: WebKit's speech recognition turns speech into text in the draft
// as the user talks. Nothing is sent; the user reads the draft, edits it and sends it as usual. macOS asks for the
// microphone and speech recognition the first time (src-tauri/Info.plist gives the reasons it shows).
import { type ComponentProps, type RefObject, useEffect, useRef, useState } from "react";
import { MicIcon } from "./icons";
import { isRemote } from "./transport";
import { usePhone } from "./util";

// The parts of the Web Speech API's SpeechRecognition used here.
type Alternative = { transcript: string };
type Recognition = {
  continuous: boolean;
  interimResults: boolean;
  lang: string;
  onresult: ((e: { results: ArrayLike<ArrayLike<Alternative>> }) => void) | null;
  onerror: ((e: { error: string }) => void) | null;
  onend: (() => void) | null;
  onstart: (() => void) | null;
  onaudiostart: (() => void) | null;
  start(): void;
  stop(): void;
  abort(): void;
};
type Engine = new () => Recognition;

// WKWebView has only the prefixed name.
const engine = () => {
  const w = window as unknown as { SpeechRecognition?: Engine; webkitSpeechRecognition?: Engine };
  return w.SpeechRecognition ?? w.webkitSpeechRecognition;
};

const NOT_ALLOWED = "Dictation is not allowed. Allow Harness to use the microphone and speech recognition in System Settings › Privacy & Security, then try again.";
const ERRORS: Record<string, string> = {
  "not-allowed": NOT_ALLOWED,
  "service-not-allowed": NOT_ALLOWED,
  "audio-capture": "Dictation found no microphone.",
  network: "Dictation could not reach speech recognition.",
  "no-speech": "Dictation heard nothing and stopped.",
};
// How long a session may go without a result before it counts as hearing nothing. An app without microphone access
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

// Every result so far, final and still being recognised, as one line of words.
const heard = (results: ArrayLike<ArrayLike<Alternative>>) =>
  Array.from(results, (result) => result[0].transcript.trim())
    .filter(Boolean)
    .join(" ");

type Field = HTMLTextAreaElement | HTMLInputElement;

// Dictation into the draft `text` of the field `box`, at its caret. Each result replaces the words still being
// recognised and keeps the ones that are final. Errors go to `onError` (null clears it when listening starts).
// `cancel` stops and drops what is still to come: call it on sending and on typing. Changing `agent`, unmounting, or
// the window taking the phone layout cancels too.
export function useDictation(box: RefObject<Field | null>, text: string, setText: (text: string) => void, onError: (error: string | null) => void, agent?: string) {
  const phone = usePhone();
  const available = !isRemote && !phone && !!engine();
  const [listening, setListening] = useState(false);
  const session = useRef<Recognition | null>(null);
  const silenceTimer = useRef<ReturnType<typeof setTimeout>>(undefined);
  const latest = useRef({ text, setText, onError });
  latest.current = { text, setText, onError };

  const cancel = () => {
    clearTimeout(silenceTimer.current);
    const r = session.current;
    if (!r) return;
    session.current = null;
    r.onresult = r.onerror = r.onend = r.onstart = r.onaudiostart = null;
    r.abort();
    setListening(false);
  };
  useEffect(() => cancel, [agent, available]);

  function start() {
    cancel();
    const Engine = engine()!;
    const r = new Engine();
    const { text } = latest.current;
    const before = text.slice(0, box.current?.selectionStart ?? text.length);
    const after = text.slice(box.current?.selectionEnd ?? text.length);
    r.continuous = true;
    r.interimResults = true;
    r.lang = navigator.language;
    // Red only once the recogniser has started; WebKit can return from start() and never listen.
    r.onstart = r.onaudiostart = () => setListening(true);
    r.onresult = (e) => {
      clearTimeout(silenceTimer.current);
      latest.current.setText(splice(before, heard(e.results), after));
    };
    r.onerror = (e) => e.error !== "aborted" && latest.current.onError(dictationError(e.error));
    r.onend = () => {
      clearTimeout(silenceTimer.current);
      session.current = null;
      setListening(false);
    };
    latest.current.onError(null);
    try {
      r.start();
      session.current = r;
      silenceTimer.current = setTimeout(() => {
        latest.current.onError(HEARD_NOTHING);
        cancel();
      }, SILENCE_MS);
    } catch (e) {
      latest.current.onError(`Dictation did not start: ${String(e)}`);
    }
  }

  // The second click: the words still being recognised arrive, and are kept, before it ends.
  function stop() {
    setListening(false);
    session.current?.stop();
  }

  return { available, listening, toggle: () => (listening ? stop() : start()), cancel };
}

// The microphone beside a message box: starts and stops dictation. None on the phone page, for a guest, or where
// WebKit has no speech recognition.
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
