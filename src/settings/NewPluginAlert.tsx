import { useEffect, useRef, useState } from "react";
import { invoke, isRemote } from "../transport";
import { handsOn } from "./handsOn";

// Opens when an agent's start found a Claude Code plugin of the user's that Harness has not asked about yet
// (plugins.rs). It stays off for every agent until answered, so it cannot be dismissed without an answer.
export function NewPluginAlert() {
  const dialog = useRef<HTMLDialogElement>(null);
  const [pending, setPending] = useState<string[]>([]);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const load = () => invoke<string[]>("pending_plugins").then(setPending, () => {});
    load();
    const timer = setInterval(load, 5000);
    return () => clearInterval(timer);
  }, []);
  const id = pending[0];
  useEffect(() => {
    if (id && !dialog.current?.open) dialog.current?.showModal();
    if (!id && dialog.current?.open) dialog.current.close();
  }, [id]);
  const answer = (allow: boolean) =>
    invoke("decide_plugin", { id, allow }).then(
      () => {
        setError(null);
        setPending((p) => p.slice(1));
      },
      (e) => setError(String(e)),
    );
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="new-plugin-title" onCancel={(e) => e.preventDefault()}>
      <h2 id="new-plugin-title">New plugin: {id}</h2>
      <p>
        An agent Harness started found a Claude Code plugin you installed, {id}. A plugin can run code every time an agent
        starts, and a slow one slows every agent, so Harness keeps it off for its agents unless you let it through.
      </p>
      <p className="muted">You can change this later for each persona in Settings, under Personas.</p>
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => answer(false)}>
          No, keep it off in Harness
        </button>
        <button type="button" className="close" data-primary onClick={() => answer(true)}>
          Yes, give it to every agent
        </button>
      </div>
    </dialog>
  );
}

// Tells the Mac app the user is at this window, so it holds phone notifications back (push.rs). Capture phase, so a
// terminal or input that stops an event still counts; at most once every 5 seconds. Never on the phone.
if (!isRemote) {
  let last = 0;
  const using = () => {
    handsOn.mark();
    if (Date.now() - last < 5000) return;
    last = Date.now();
    invoke("mac_in_use").catch(() => {});
  };
  for (const type of ["mousemove", "mousedown", "keydown", "wheel"]) addEventListener(type, using, { capture: true, passive: true });
}
