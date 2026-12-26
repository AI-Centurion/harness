import { ExternalIcon } from "../icons";
import { openLink } from "../util";
import { SKIPPED, StateMark, TimeTaken } from "./RunState";
import { StepLog } from "./StepLog";
import { type JobStep, type RunJob } from "./types";
import { useRepeatedCommand } from "./useRepeatedCommand";
import { useFollowedState } from "../follow/screenStates";

// Each read is a request to GitHub, which allows 5000 an hour.
const STEPS_MS = 5000;

const allEnded = (jobs: RunJob[]) => jobs.length > 0 && jobs.every((j) => j.status === "completed");

// The jobs of a run and their steps, read again until every job has ended.
export function RunSteps({ itemId, runId, runUrl }: { itemId: number; runId: number; runUrl: string }) {
  const { answer: jobs, error } = useRepeatedCommand<RunJob[]>("github_run_jobs", { itemId, runId }, STEPS_MS, allEnded);
  return (
    <div className="github-steps">
      {error && <p className="error">{error}</p>}
      {!jobs && !error && <p className="muted">Loading…</p>}
      {jobs?.map((job) => (
        <section key={job.id} aria-label={job.name}>
          {jobs.length > 1 && <h4>{job.name}</h4>}
          {job.steps.length === 0 && job.status !== "completed" && <p className="muted">Waiting for a runner…</p>}
          {/* A step that has not started has no log or time to show. */}
          {job.steps
            .filter((s) => s.started_at !== null && s.conclusion !== SKIPPED)
            .map((step) => (
              <StepEntry
                key={step.number}
                step={step}
                url={`${runUrl}/job/${job.id}#step:${step.number}:1`}
                log={{ itemId, runId, jobId: job.id, step: step.number }}
              />
            ))}
        </section>
      ))}
    </div>
  );
}

// One step: its state, name and time. A click opens its log; a failed step's is open from the start.
function StepEntry({ step, url, log }: { step: JobStep; url: string; log: { itemId: number; runId: number; jobId: number; step: number } }) {
  const [openedByUser, setOpenedByUser] = useFollowedState<boolean | null>(`github-step:${log.jobId}:${log.step}`, null);
  const open = openedByUser ?? step.conclusion === "failure";
  const ended = step.status === "completed";
  return (
    <>
      <div className="github-run">
        <button className="run-row" aria-expanded={open} onClick={() => setOpenedByUser(!open)}>
          <StateMark conclusion={ended ? step.conclusion : null} />
          <span className="github-step-name">{step.name}</span>
          <TimeTaken start={step.started_at!} end={ended ? step.completed_at : null} />
        </button>
        <button className="github-run-link" aria-label={`Open ${step.name}'s log on GitHub`} onClick={() => openLink(url, true)}>
          <ExternalIcon />
        </button>
      </div>
      {open && (ended ? <StepLog {...log} /> : <p className="muted">GitHub gives this step's log when the step ends.</p>)}
    </>
  );
}
