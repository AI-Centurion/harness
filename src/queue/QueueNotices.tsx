import { plural } from "../util";

// Why the project's queued items do not start (queue.rs `Ahead`): the project above it they wait for, with its count of
// items left, or the agent work line in the project list.
export type Ahead = { waits: [string, number] } | "below_line";

// Whether the queue is paused, else what it waits for, and the last error.
export function QueueNotices({ paused, ahead, error }: { paused: boolean; ahead: Ahead | null; error: string | null }) {
  return (
    <>
      {paused && <p className="muted queue-ahead">Paused: no new item starts. Items already working carry on.</p>}
      {!paused && ahead === "below_line" && <p className="muted queue-ahead">Below the agent work line: no new item starts.</p>}
      {!paused && ahead && ahead !== "below_line" && (
        <p className="muted queue-ahead">
          Waiting for {ahead.waits[0]}: {plural(ahead.waits[1], "item", "items")} ahead
        </p>
      )}
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
