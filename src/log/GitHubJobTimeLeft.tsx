import { useNow } from "../diff/useNow";

// The last half hour of a job, shown in the warning colour.
const WARN_FROM_MINUTES = 30;

// "5 h 12 min left", or "42 min left" in the last hour; never below zero.
export function jobTimeLeft(minutes: number) {
  const left = Math.max(0, Math.floor(minutes));
  return left < 60 ? `${left} min left` : `${Math.floor(left / 60)} h ${left % 60} min left`;
}

// How long GitHub lets an agent's job run before it ends it, counting down on this device's clock.
export function GitHubJobTimeLeft({ endsAt }: { endsAt: number }) {
  const minutes = (endsAt * 1000 - useNow(true)) / 60_000;
  return (
    <span
      className={`persona github-time-left${minutes < WARN_FROM_MINUTES ? " warn" : ""}`}
      title="GitHub ends a job after six hours; Harness then starts another that resumes the session."
    >
      {jobTimeLeft(minutes)}
    </span>
  );
}
