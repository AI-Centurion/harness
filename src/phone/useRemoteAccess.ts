import { useEffect, useState, type RefObject } from "react";
import { invoke } from "../transport";
import { type PushPhone, type RemoteStatus, type RunRemote } from "./remote";

// Opens the dialog and checks phone access now and every 5 seconds; each answer refreshes the list of phones.
export function useRemoteAccess(dialog: RefObject<HTMLDialogElement | null>) {
  const [status, setStatus] = useState<RemoteStatus | null>(null);
  const [phones, setPhones] = useState<PushPhone[]>([]);
  const [error, setError] = useState<string | null>(null);
  const run: RunRemote = (call) =>
    call.then((s) => (setStatus(s), setError(null)), (e) => setError(String(e))).then(() => invoke<PushPhone[]>("push_phones").then(setPhones, () => {}));
  // Focus goes back here on close, as in SettingsForm.
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    const check = () => run(invoke<RemoteStatus>("remote_access"));
    check();
    const timer = setInterval(check, 5000);
    return () => (clearInterval(timer), before?.focus());
  }, [before]);
  return { status, phones, error, run };
}
