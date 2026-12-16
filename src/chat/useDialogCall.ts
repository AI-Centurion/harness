import { type RefObject, useState } from "react";
import { invoke } from "../transport";

// A dialog's call to the back end: while it runs `busy`; when it works, `done` and the dialog closes; when it fails,
// the dialog stays open with the `error`.
export function useDialogCall(dialog: RefObject<HTMLDialogElement | null>, done: () => void) {
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function call(cmd: string, args: Record<string, unknown>) {
    setBusy(true);
    try {
      await invoke(cmd, args);
      done();
      dialog.current?.close();
    } catch (err) {
      setError(String(err));
      setBusy(false);
    }
  }
  return { busy, error, call };
}
