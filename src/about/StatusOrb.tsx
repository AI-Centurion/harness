import { useState } from "react";
import { usePoll } from "./usePoll";
import { StatusDialog } from "./StatusDialog";
import type { MemoryUser } from "./MemoryUserList";

// A problem with the Mac, from health.rs; resets_at is when it clears by itself, and memory_users is empty unless memory is short.
type Warning = { title: string; description: string; resets_at: number | null; memory_users: MemoryUser[] };

// undefined until the first answer; a string when the last check failed.
export type Health = Warning[] | string | undefined;

function describeHealth(warnings: Health) {
  if (warnings === undefined) return "Status: checking";
  if (typeof warnings === "string") return "Status: could not be checked";
  const n = warnings.length;
  return n ? `Status: ${n} warning${n === 1 ? "" : "s"}` : "Status: all good";
}

function pickOrbClass(warnings: Health) {
  if (!Array.isArray(warnings)) return "orb unknown";
  return warnings.length ? "orb warning" : "orb";
}

// The orb beside the version: green with no warnings, flashing red with some, grey when the Mac could not be asked
// (the phone has lost it). A click lists the warnings.
export function StatusOrb() {
  const [warnings, setWarnings] = useState<Health>();
  const [open, setOpen] = useState(false);
  usePoll<Warning[]>("health", 30_000, setWarnings, (e) => setWarnings(String(e)));
  const n = Array.isArray(warnings) ? warnings.length : 0;
  const label = describeHealth(warnings);
  return (
    <>
      <button className="status-open" aria-label={label} title={label} onClick={() => setOpen(true)}>
        <span className={pickOrbClass(warnings)} />
        {n > 0 && <span aria-hidden="true">{n}</span>}
      </button>
      {open && <StatusDialog warnings={warnings} onClose={() => setOpen(false)} />}
    </>
  );
}
