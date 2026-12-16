import { useRef, useState, type KeyboardEvent } from "react";
import { NameError } from "./NameError";

// Resolves to null on success, or the error message to show.
export type Submit = (name: string) => Promise<string | null>;

// What a key in the name field does: Enter (outside an input method's composing) saves, Escape cancels.
function readNameKey(e: KeyboardEvent<HTMLInputElement>): "submit" | "cancel" | undefined {
  if (e.key === "Enter" && !e.nativeEvent.isComposing) return "submit";
  if (e.key === "Escape") return "cancel";
}

// An empty name, or the one the field started with, is not worth saving.
function isUnchangedName(value: string, initial: string) {
  const name = value.trim();
  return !name || name === initial;
}

// The input's attributes that point at the error below it, while there is one.
const describeError = (error: string | null, errorId: string) => (error ? { "aria-invalid": true, "aria-describedby": errorId } : {});

export function NameField({
  id,
  label,
  initial = "",
  onSubmit,
  onCancel,
}: {
  id: string;
  label: string;
  initial?: string;
  onSubmit: Submit;
  onCancel: () => void;
}) {
  const [value, setValue] = useState(initial);
  const [error, setError] = useState<string | null>(null);
  const errorId = `${id}-error`;
  // Set once Enter, Escape or a blur has acted, so the blur that follows (or the unmount) does not act again.
  const done = useRef(false);

  async function submit() {
    done.current = true;
    const err = await onSubmit(value);
    if (err) done.current = false;
    setError(err);
  }

  function cancel() {
    done.current = true;
    onCancel();
  }

  async function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    const action = readNameKey(e);
    if (!action) return;
    e.preventDefault();
    if (action === "cancel") cancel();
    else if (!done.current) await submit();
  }

  // Clicking out saves, unless the name is empty or unchanged; then the field just closes.
  function onBlur() {
    // The window losing focus (switching apps) is not clicking out; the field keeps its edit.
    if (done.current || !document.hasFocus()) return;
    if (isUnchangedName(value, initial)) cancel();
    else submit();
  }

  return (
    <div className="field">
      <input
        id={id}
        autoFocus
        aria-label={label}
        value={value}
        onChange={(e) => setValue(e.target.value)}
        onKeyDown={onKeyDown}
        onBlur={onBlur}
        onFocus={(e) => e.target.select()}
        {...describeError(error, errorId)}
      />
      <NameError id={errorId} error={error} />
    </div>
  );
}
