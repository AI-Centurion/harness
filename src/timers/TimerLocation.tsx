import { TimerSecrets } from "./TimerSecrets";
import type { TimerSettings } from "./timers";
import { useAnswer } from "./useAnswer";

type TimerLocationProps = {
  project: string;
  repository: string | null;
  secrets: string[];
  onChange: (over: Partial<TimerSettings>) => void;
};

// Where the project's timers can run on GitHub (commands/timers.rs): its repositories, and the Mac's time zone, which
// GitHub will read the cron strings in.
export type GitHubTimerOptions = { repositories: string[]; timezone: string | null };

// Where the timer runs, this Mac or one of the project's repositories, and for a repository when GitHub really starts
// it, how a change gets there and which secrets its commands get.
export function TimerLocation({ project, repository, secrets, onChange }: TimerLocationProps) {
  const { answer: options, error } = useAnswer<GitHubTimerOptions>("github_timer_options", { project });
  const repositories = options?.repositories ?? [];
  // A repository that left the project stays shown until another is chosen.
  const shown = repository && !repositories.includes(repository) ? [...repositories, repository] : repositories;
  return (
    <>
      <label>
        Runs on
        <select value={repository ?? ""} onChange={(e) => onChange({ repository: e.target.value || null, secrets: [] })}>
          <option value="">This Mac</option>
          {shown.map((name) => (
            <option key={name} value={name}>
              GitHub, in {name}
            </option>
          ))}
        </select>
      </label>
      {error && <p className="error">{error}</p>}
      {repository && (
        <>
          <p className="muted">
            Runs also while this Mac is off. GitHub reads the cron string in the time zone {options?.timezone ?? "of this Mac"}, at most every 5 minutes, and often starts some minutes late. What a run
            finds becomes an issue in the repository, which everyone who can read the repository can see. Saving opens a pull request there, and the change takes effect once it is merged.
          </p>
          <TimerSecrets project={project} repository={repository} chosen={secrets} onChange={(chosen) => onChange({ secrets: chosen })} />
        </>
      )}
    </>
  );
}
