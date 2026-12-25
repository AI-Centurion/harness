import { workOn } from "../util";
import { AgentIcon } from "../icons";

type Busy = ReturnType<typeof workOn>;

// "Agent 2, odd-yak on GitHub", without the parts the agent does not have.
const describeAgent = ({ number, agentName, onGitHub }: Busy[number]) => {
  const numbered = number === undefined ? "Agent" : `Agent ${number}`;
  const named = agentName ? `${numbered}, ${agentName}` : numbered;
  return onGitHub ? `${named} on GitHub` : named;
};

// Each agent on the branch: its name, which opens its log, then what it is doing or that it waits.
export function BusyWorkers({ busy, onWorker }: { busy: Busy; onWorker: (id: number) => void }) {
  return (
    <>
      {busy.map((w) => (
        <div key={`worker-${w.item}`} className="muted busy-row">
          <button className="busy-agent" aria-label={`Open the log of ${describeAgent(w)}`} title={w.name} onClick={() => onWorker(w.item)}>
            <AgentIcon onGitHub={w.onGitHub} /> {describeAgent(w)}
          </button>
          {w.working ? (
            <span className="spinner" aria-hidden="true" />
          ) : (
            <span className="hourglass" aria-hidden="true">
              ⏳
            </span>
          )}
          <span>{w.working ? w.text || "working" : "waiting"}</span>
        </div>
      ))}
    </>
  );
}
