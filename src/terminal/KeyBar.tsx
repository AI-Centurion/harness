import { useRef, type ChangeEvent } from "react";
import { ImageIcon } from "../icons";

// The phone layout's key bar (see .keybar in styles.css): keys a phone keyboard lacks, as the bytes xterm sends for them.
// The kind, if any, is a class on the button: the arrows tinted as a group, Ctrl+C red at the end.
const KEY_BAR: [label: string, name: string, bytes: string, kind?: "arrow" | "danger"][] = [
  ["Esc", "Escape", "\x1b"],
  ["Tab", "Tab", "\t"],
  ["⇧Tab", "Shift+Tab", "\x1b[Z"],
  ["←", "Left", "\x1b[D", "arrow"],
  ["↑", "Up", "\x1b[A", "arrow"],
  ["↓", "Down", "\x1b[B", "arrow"],
  ["→", "Right", "\x1b[C", "arrow"],
  ["^C", "Ctrl+C", "\x03", "danger"],
];

/** `onKey` gets a pressed key's bytes, `onImages` the files picked with "Add image". */
export function KeyBar({ onKey, onImages }: { onKey: (bytes: string) => void; onImages: (files: File[]) => void }) {
  const imageInput = useRef<HTMLInputElement>(null);
  function takePickedImages(e: ChangeEvent<HTMLInputElement>) {
    const files = [...(e.target.files ?? [])];
    e.target.value = "";
    onImages(files);
  }
  return (
    <div className="keybar" role="toolbar" aria-label="Terminal keys">
      {KEY_BAR.map(([label, name, bytes, kind], i) => [
        // Away from Esc and Ctrl+C, so a missed tap cannot interrupt Claude.
        i === 3 && (
          <button key="image" aria-label="Add image" title="Add image" onClick={() => imageInput.current?.click()}>
            <ImageIcon />
          </button>
        ),
        // Mousedown would move focus off the terminal and close the on-screen keyboard.
        <button key={name} className={kind} aria-label={name} onMouseDown={(e) => e.preventDefault()} onClick={() => onKey(bytes)}>
          {label}
        </button>,
      ])}
      <input ref={imageInput} type="file" accept="image/*" multiple hidden onChange={takePickedImages} />
    </div>
  );
}
