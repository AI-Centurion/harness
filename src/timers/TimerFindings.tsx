import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { shortTime, type TimerFinding } from "./timers";

type TimerFindingsProps = {
  project: string;
  timer: number;
  // Starts a conversation about a finding; false when it could not.
  onChat: (text: string) => Promise<boolean>;
  // Shows the conversation of queue item `item`, the run that found it.
  onRun: (item: number) => void;
};

// What the timer's runs found, newest first, polled while shown; each can start a conversation or become a ticket.
export function TimerFindings({ project, timer, onChat, onRun }: TimerFindingsProps) {
  const [findings, setFindings] = useState<TimerFinding[] | string | null>(null);
  // Each finding's Create ticket: adding, added, or the error that stopped it.
  const [tickets, setTickets] = useState<Record<number, "adding" | "added" | { error: string }>>({});

  useEffect(() => {
    let stopped = false;
    const load = () => invoke<TimerFinding[]>("timer_findings", { id: timer }).then((f) => !stopped && setFindings(f), (e) => !stopped && setFindings(String(e)));
    load();
    const poll = setInterval(load, 15000);
    return () => {
      stopped = true;
      clearInterval(poll);
    };
  }, [timer]);

  async function ticket(f: TimerFinding) {
    setTickets((t) => ({ ...t, [f.id]: "adding" }));
    const state = await invoke("add_queue_item", { project, text: f.text, images: [] }).then(() => "added" as const, (e) => ({ error: String(e) }));
    setTickets((t) => ({ ...t, [f.id]: state }));
  }

  if (findings === null) return <p className="muted">Loading findings…</p>;
  if (typeof findings === "string") return <p className="error">{findings}</p>;
  if (!findings.length) return <p className="muted">No findings yet.</p>;
  return (
    <ol className="timer-findings">
      {findings.map((f) => (
        <li key={f.id}>
          <p className="muted">
            {f.queue_item === null ? `Run ${f.run}` : <button className="timer-run" onClick={() => onRun(f.queue_item!)}>Run {f.run}</button>}, {shortTime(f.run_started)}
          </p>
          <p className="timer-text">{f.text}</p>
          <div className="actions">
            <button onClick={() => onChat(`A Harness timer's run found this issue:\n\n${f.text}\n\nLook into it with me.`)}>Chat</button>
            {tickets[f.id] === "added" ? (
              <span className="muted">Added to the queue.</span>
            ) : (
              <button disabled={tickets[f.id] === "adding"} onClick={() => ticket(f)}>
                Create ticket
              </button>
            )}
          </div>
          {typeof tickets[f.id] === "object" && <p className="error">{(tickets[f.id] as { error: string }).error}</p>}
        </li>
      ))}
    </ol>
  );
}
