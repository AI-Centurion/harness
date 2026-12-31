import { useState } from "react";
import { TimerLocation } from "./TimerLocation";
import { plainCron, type TimerSettings } from "./timers";

type TimerFormProps = {
  project: string;
  settings: TimerSettings;
  // What the save button says, such as "Add timer".
  submit: string;
  // Saves; resolves to an error message, or null when it saved.
  onSave: (settings: TimerSettings) => Promise<string | null>;
  onCancel?: () => void;
};

// The cron string, said back in plain words as it is typed, where the timer runs, and the prompt each run starts with.
export function TimerForm({ project, settings: start, submit, onSave, onCancel }: TimerFormProps) {
  const [settings, setSettings] = useState(start);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const change = (over: Partial<TimerSettings>) => setSettings((s) => ({ ...s, ...over }));
  const { cron, prompt, repository, secrets } = settings;
  const words = plainCron(cron);

  async function save() {
    setBusy(true);
    setError(await onSave({ ...settings, cron: cron.trim() }));
    setBusy(false);
  }

  return (
    <form
      className="timer-form"
      onSubmit={(e) => {
        e.preventDefault();
        void save();
      }}
    >
      <label>
        Cron string
        <input value={cron} onChange={(e) => change({ cron: e.target.value })} placeholder="0 * * * *" spellCheck={false} autoCapitalize="off" autoCorrect="off" />
      </label>
      <p className={words ? "muted" : "error"}>{words ?? "Write five fields: minute, hour, day of month, month and day of week."}</p>
      <TimerLocation project={project} repository={repository} secrets={secrets} onChange={change} />
      <label>
        Prompt
        <textarea value={prompt} onChange={(e) => change({ prompt: e.target.value })} rows={8} placeholder="Check the production logs and the database for errors since the last run." />
      </label>
      {error && <p className="error">{error}</p>}
      <div className="actions">
        {onCancel && (
          <button type="button" disabled={busy} onClick={onCancel}>
            Cancel
          </button>
        )}
        <button type="submit" className="primary" disabled={busy || !words || !prompt.trim()}>
          {submit}
        </button>
      </div>
    </form>
  );
}
