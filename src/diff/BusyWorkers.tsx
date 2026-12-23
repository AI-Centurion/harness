import { workOn } from "../util";
import { AgentIcon } from "../icons";

export function BusyWorkers({ busy, onWorker }: { busy: ReturnType<typeof workOn>; onWorker: (id: number) => void }) {
  return (
    <>
      {busy.map((w) => (
        <div key={`worker-${w.item}`} className="muted busy-row">
          <button className="busy-icon" aria-label="Open the queue worker's log" title={w.name} onClick={() => onWorker(w.item)}>
            <AgentIcon number={w.number} name={w.agentName} onGitHub={w.onGitHub} />
          </button>
          {w.working ? (
            <span className="spinner" role="img" aria-label="Working" />
          ) : (
            <span className="hourglass" role="img" aria-label="Waiting">
              ⏳
            </span>
          )}
          {w.working && w.text && <span>{w.text}</span>}
        </div>
      ))}
    </>
  );
}
