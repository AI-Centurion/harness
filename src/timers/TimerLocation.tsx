import { useId } from "react";
import { HelpTip } from "../HelpTip";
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

// The repositories to choose from. One that left the project stays shown until another is chosen.
const shownRepositories = (repositories: string[], chosen: string | null) => (chosen && !repositories.includes(chosen) ? [...repositories, chosen] : repositories);

// Where the timer runs, this Mac or one of the project's repositories, and for a repository which secrets its commands
// get. What running on GitHub means is under the info icon.
export function TimerLocation({ project, repository, secrets, onChange }: TimerLocationProps) {
  const id = useId();
  const { answer: options, error } = useAnswer<GitHubTimerOptions>("github_timer_options", { project });
  const shown = shownRepositories(options?.repositories || [], repository);
  return (
    <>
      <div className="timer-location">
        <label htmlFor={id}>Runs on</label>
        <RunsOnHelp timezone={options?.timezone || "of this Mac"} />
      </div>
      <select id={id} value={repository || ""} onChange={(e) => onChange({ repository: e.target.value || null, secrets: [] })}>
        <option value="">This Mac</option>
        {shown.map((name) => (
          <option key={name} value={name}>
            GitHub: {name}
          </option>
        ))}
      </select>
      {error && <p className="error">{error}</p>}
      {repository && <TimerSecrets project={project} repository={repository} chosen={secrets} onChange={(chosen) => onChange({ secrets: chosen })} />}
    </>
  );
}

function RunsOnHelp({ timezone }: { timezone: string }) {
  return (
    <HelpTip about="Runs on">
      <p>On GitHub a timer also runs while this Mac is off.</p>
      <p>GitHub reads the cron string in the time zone {timezone}. It runs a timer at most every 5 minutes, and often starts some minutes late.</p>
      <p>What a run finds becomes an issue, which everyone who can read the repository can see.</p>
      <p>Saving opens a pull request in the repository. The change takes effect once it is merged.</p>
    </HelpTip>
  );
}
