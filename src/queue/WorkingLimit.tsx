import { type QueueCall } from "../util";

// How many of this project's items may be worked on at a time, up to the "Agents in parallel" setting.
export function WorkingLimit({ project, limit, call, busy, onChange }: { project: string; limit: [number, number]; call: QueueCall; busy: boolean; onChange?: () => void }) {
  return (
    <label title="The most items of this project worked on at a time">
      Work in Progress Limit{" "}
      <select value={limit[0]} disabled={busy} onChange={(e) => (call("set_queue_working_limit", { project, n: Number(e.target.value) }), onChange?.())}>
        {Array.from({ length: limit[1] + 1 }, (_, n) => (
          <option key={n} value={n}>
            {n}
          </option>
        ))}
      </select>
    </label>
  );
}
