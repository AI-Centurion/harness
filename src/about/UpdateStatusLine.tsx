import { describeUpdate, type UpdateStatus } from "./updateStatus";

// The update's state for screen readers alone, or a failed upgrade's reason or why it waits, which show.
export function UpdateStatusLine({ status }: { status: UpdateStatus }) {
  const failure = status.state === "available" && status.failed ? `Could not update: ${status.failed}` : null;
  const waiting = status.state === "available" ? status.waiting : null;
  const className = failure ? "update-failed" : waiting ? "update-waiting" : "sr-only";
  return (
    <span role="status" className={className}>
      {failure ?? waiting ?? describeUpdate(status)}
    </span>
  );
}
