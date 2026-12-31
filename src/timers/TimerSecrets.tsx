import { openLink } from "../about/links";
import { useAnswer } from "./useAnswer";

type TimerSecretsProps = {
  project: string;
  repository: string;
  chosen: string[];
  onChange: (chosen: string[]) => void;
};

// The names of the repository's secrets, to tick those the timer's commands get. A chosen one the repository does not
// have is marked, as its runs would get an empty value.
export function TimerSecrets({ project, repository, chosen, onChange }: TimerSecretsProps) {
  const { answer: existing, error } = useAnswer<string[]>("timer_secret_names", { project, repository });
  const names = [...new Set([...(existing || []), ...chosen])].sort();
  const toggle = (name: string) => onChange(chosen.includes(name) ? chosen.filter((c) => c !== name) : [...chosen, name]);
  return (
    <fieldset className="timer-secrets">
      <legend>Secrets its commands get</legend>
      {error && <p className="error">{error}</p>}
      {!existing && !error && <p className="muted">Loading the repository's secrets…</p>}
      {existing && !names.length && <p className="muted">The repository has no secrets.</p>}
      {names.map((name) => (
        <label key={name}>
          <input type="checkbox" checked={chosen.includes(name)} onChange={() => toggle(name)} />
          <code>{name}</code>{" "}
          {existing && !existing.includes(name) && <span className="error">not in the repository</span>}
        </label>
      ))}
      <a href={`https://github.com/${repository}/settings/secrets/actions`} onClick={openLink}>
        Add a secret on GitHub
      </a>
    </fieldset>
  );
}
