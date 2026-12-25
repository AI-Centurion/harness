import { useEffect, useRef, useState } from "react";
import { MemoryUserList } from "./MemoryUserList";
import { type Health } from "./StatusOrb";

export function StatusDialog({ warnings, onClose }: { warnings: Health; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // Focus goes back here on close.
  const [before] = useState(() => document.activeElement as HTMLElement | null);
  useEffect(() => {
    dialog.current?.showModal();
    return () => before?.focus();
  }, [before]);
  const when = (secs: number) => new Date(secs * 1000).toLocaleString([], { weekday: "long", hour: "2-digit", minute: "2-digit" });
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="status-title" onClose={onClose}>
      <h2 id="status-title">Status</h2>
      {typeof warnings === "string" ? (
        <p className="error">Could not check the Mac: {warnings}</p>
      ) : warnings === undefined ? (
        <p className="muted">Checking…</p>
      ) : warnings.length === 0 ? (
        <p>Everything is fine: no problems found.</p>
      ) : (
        warnings.map((w) => (
          <section key={w.title}>
            <h3>{w.title}</h3>
            <p>
              {w.description}
              {w.resets_at ? ` It resets ${when(w.resets_at)}.` : null}
            </p>
            {w.memory_users.length > 0 && <MemoryUserList users={w.memory_users} />}
          </section>
        ))
      )}
      <div className="settings-row settings-actions">
        <button className="close" data-primary onClick={() => dialog.current?.close()}>
          Close
        </button>
      </div>
    </dialog>
  );
}
