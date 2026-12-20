import { useState } from "react";
import { plainCron } from "./timers";

type TimerFormProps = {
  cron: string;
  prompt: string;
  // What the save button says, such as "Add timer".
  submit: string;
  // Saves; resolves to an error message, or null when it saved.
  onSave: (cron: string, prompt: string) => Promise<string | null>;
  onCancel?: () => void;
};

// The cron string, said back in plain words as it is typed, and the prompt each run starts with.
export function TimerForm({ cron: startCron, prompt: startPrompt, submit, onSave, onCancel }: TimerFormProps) {
  const [cron, setCron] = useState(startCron);
  const [prompt, setPrompt] = useState(startPrompt);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const words = plainCron(cron);

  async function save() {
    setBusy(true);
    setError(await onSave(cron.trim(), prompt));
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
        <input value={cron} onChange={(e) => setCron(e.target.value)} placeholder="0 * * * *" spellCheck={false} autoCapitalize="off" autoCorrect="off" />
      </label>
      <p className={words ? "muted" : "error"}>{words ?? "Write five fields: minute, hour, day of month, month and day of week."}</p>
      <label>
        Prompt
        <textarea value={prompt} onChange={(e) => setPrompt(e.target.value)} rows={8} placeholder="Check the production logs and the database for errors since the last run." />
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
