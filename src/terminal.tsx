import { useEffect, useRef, useState } from "react";
import type { Terminal } from "@xterm/xterm";
import { MAX_IMAGES } from "./images";
import { connectToMac, type SetupProgram } from "./terminal/connectToMac";
import { KeyBar } from "./terminal/KeyBar";
import { mountTerminal } from "./terminal/mountTerminal";
import { interceptPastedImages, useTerminalImages, type ImageNote } from "./terminal/useTerminalImages";

/** Types a key bar key, by way of term.input so its bytes take the typed keys' path to tmux. Arrows follow the application cursor mode as xterm's do. */
function pressKey(term: Terminal | null, bytes: string) {
  // oxlint-disable-next-line no-control-regex -- an arrow key's bytes start with the escape character.
  term?.input(term.modes.applicationCursorKeysMode && /^\x1b\[[A-D]$/.test(bytes) ? bytes.replace("[", "O") : bytes);
}

function ImageNoteLine({ note }: { note: ImageNote }) {
  return (
    <p className={`term-note ${note.error ? "error" : "muted"}`} role={note.error ? "alert" : "status"}>
      {note.text}
    </p>
  );
}

// A live, typeable terminal attached to a tmux session. Stays mounted while hidden so switching is instant. With `setup`
// instead, the first-start setup's program (read once, when it opens).
function SessionTerminal({
  tmuxSession,
  setup,
  shown,
  onLink,
  onExit,
}: {
  tmuxSession?: string;
  setup?: SetupProgram;
  shown: boolean;
  onLink: (url: string) => void;
  onExit?: () => void;
}) {
  const el = useRef<HTMLDivElement>(null);
  // Read at click time, so the terminal is not remounted when the handler changes.
  const link = useRef(onLink);
  link.current = onLink;
  const term = useRef<Terminal | null>(null);
  const [error, setError] = useState<string | null>(null);
  const { imageNote, addImages } = useTerminalImages(term);

  useEffect(() => {
    const host = el.current!;
    const { term: mounted, dispose } = mountTerminal(host, (url) => link.current(url));
    term.current = mounted;
    const disconnect = connectToMac(mounted, { tmuxSession, setup }, setError, onExit);
    const stopIntercepting = interceptPastedImages(host, addImages);
    return () => {
      stopIntercepting();
      disconnect();
      dispose();
      term.current = null;
    };
  }, [tmuxSession]);

  useEffect(() => {
    if (shown) term.current?.focus();
  }, [shown]);

  function addPickedImages(files: File[]) {
    addImages(files.slice(0, MAX_IMAGES));
    term.current?.focus();
  }

  return (
    <div className="pane" hidden={!shown}>
      {error && <p className="error">{error}</p>}
      <div ref={el} className="term" />
      {imageNote && <ImageNoteLine note={imageNote} />}
      <KeyBar onKey={(bytes) => pressKey(term.current, bytes)} onImages={addPickedImages} />
    </div>
  );
}

export { SessionTerminal };
