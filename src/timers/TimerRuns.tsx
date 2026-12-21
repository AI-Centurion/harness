import { useCallback, useEffect, useState } from "react";
import { Markdown } from "../markdown";
import { invoke } from "../transport";
import { answerLine, needsAttention, shortTime, type TimerRun, timersChanged } from "./timers";
import { TimerFinding } from "./TimerFinding";

type TimerRunsProps = {
  project: string;
  timer: number;
  // Starts a conversation about a finding; false when it could not.
  onChat: (text: string) => Promise<boolean>;
  // Shows the conversation of queue item `item`, the run's.
  onRun: (item: number) => void;
};

// Every run of the timer, newest first, polled while shown. Each is folded to its time, a red dot when it needs a
// look, and its answer's first line; opened, it shows the whole answer, its findings and a link to its conversation.
// Opening an unseen run that needs a look marks it seen, which clears its timer's red count in the sidebar.
export function TimerRuns({ project, timer, onChat, onRun }: TimerRunsProps) {
  const [runs, setRuns] = useState<TimerRun[] | string | null>(null);
  const [version, setVersion] = useState(0);
  const reload = useCallback(() => setVersion((v) => v + 1), []);
  // Records that the user opened run `r` when it needs a look and was not seen, then has the sidebar and the runs ask again.
  const see = useCallback(
    (r: TimerRun) => {
      if (r.seen || !needsAttention(r)) return;
      // A failure (a guest may not write) leaves the mark until the next open.
      invoke("see_timer_run", { id: r.id }).then(
        () => {
          timersChanged();
          reload();
        },
        () => {},
      );
    },
    [reload],
  );

  useEffect(() => {
    let stopped = false;
    const load = () =>
      invoke<TimerRun[]>("timer_runs", { id: timer }).then(
        (r) => !stopped && setRuns(r),
        (e) => !stopped && setRuns(String(e)),
      );
    load();
    const poll = setInterval(load, 15000);
    return () => {
      stopped = true;
      clearInterval(poll);
    };
  }, [timer, version]);

  if (runs === null) return <p className="muted">Loading runs…</p>;
  if (typeof runs === "string") return <p className="error">{runs}</p>;
  if (!runs.length) return <p className="muted">No runs yet.</p>;
  return (
    <ol className="timer-runs">
      {runs.map((r) => (
        <TimerRunRow
          key={r.id}
          run={r}
          project={project}
          onChat={onChat}
          onRun={onRun}
          onTicket={reload}
          onOpen={see}
        />
      ))}
    </ol>
  );
}

type TimerRunRowProps = Omit<TimerRunsProps, "timer"> & {
  run: TimerRun;
  onTicket: () => void;
  onOpen: (r: TimerRun) => void;
};

// One run, folded to its time, red dot and answer's first line.
function TimerRunRow({
  run: r,
  project,
  onChat,
  onRun,
  onTicket,
  onOpen,
}: TimerRunRowProps) {
  return (
    <li>
      <details onToggle={(e) => e.currentTarget.open && onOpen(r)}>
        <summary>
          {needsAttention(r) && (
            <span className="dot" aria-label="Needs attention" />
          )}
          <span className="muted">{shortTime(r.started)}</span>{" "}
          {r.answer === null ? (
            <span className="muted">No answer yet.</span>
          ) : (
            answerLine(r.answer)
          )}
        </summary>
        {r.queue_item !== null && (
          <button className="timer-run" onClick={() => onRun(r.queue_item!)}>
            Open conversation
          </button>
        )}
        {r.answer !== null && <Markdown text={r.answer} />}
        {r.findings.length > 0 && (
          <ol className="timer-findings">
            {r.findings.map((f) => (
              <TimerFinding
                key={f.id}
                project={project}
                finding={f}
                onChat={onChat}
                onTicket={onTicket}
              />
            ))}
          </ol>
        )}
      </details>
    </li>
  );
}
