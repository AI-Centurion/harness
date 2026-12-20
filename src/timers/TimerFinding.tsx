import { useState } from "react";
import { invoke } from "../transport";
import type { TimerFinding as Finding } from "./timers";

type TimerFindingProps = {
  project: string;
  finding: Finding;
  // Starts a conversation about the finding; false when it could not.
  onChat: (text: string) => Promise<boolean>;
  // Called once the finding has become a ticket, so its run is read again.
  onTicket: () => void;
};

// One issue a run recorded, with Chat and Create ticket; a finding that became a ticket says so instead.
export function TimerFinding({ project, finding: f, onChat, onTicket }: TimerFindingProps) {
  // Create ticket: adding, added, or the error that stopped it.
  const [ticket, setTicket] = useState<"adding" | "added" | { error: string } | null>(null);

  async function addTicket() {
    setTicket("adding");
    const state = await invoke("ticket_timer_finding", { project, id: f.id }).then(() => "added" as const, (e) => ({ error: String(e) }));
    setTicket(state);
    if (state === "added") onTicket();
  }

  return (
    <li>
      <p className="timer-text">{f.text}</p>
      <div className="actions">
        <button onClick={() => onChat(`A Harness timer's run found this issue:\n\n${f.text}\n\nLook into it with me.`)}>Chat</button>
        {ticket === "added" || f.ticket !== null ? (
          <span className="muted">Added to the queue.</span>
        ) : (
          <button disabled={ticket === "adding"} onClick={addTicket}>
            Create ticket
          </button>
        )}
      </div>
      {typeof ticket === "object" && ticket !== null && <p className="error">{ticket.error}</p>}
    </li>
  );
}
