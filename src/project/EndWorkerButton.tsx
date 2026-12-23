import { type Worker } from "../util";
import { TrashIcon } from "../icons";

export function EndWorkerButton({ w, onEnd }: { w: Worker; onEnd?: (w: Worker) => void }) {
  const talking = w.state === "talking";
  return (
    <button
      className="remove trash"
      aria-label={talking ? `End the conversation ${w.label}` : `End the worker on ${w.label}`}
      title={talking ? "End this conversation" : "End this worker; its item goes to Stopped"}
      onClick={() => onEnd?.(w)}
    >
      <TrashIcon />
    </button>
  );
}
