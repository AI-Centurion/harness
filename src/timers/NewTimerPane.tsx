import { invoke } from "../transport";
import { TimerForm } from "./TimerForm";
import { type Timer, timersChanged } from "./timers";

// The form that adds a timer to the project, then opens it.
export function NewTimerPane({ project, onOpen }: { project: string; onOpen: (id: number) => void }) {
  return (
    <div className="pane timer-view">
      <header className="diff-head">
        <h2>New timer</h2>
      </header>
      <div className="log" tabIndex={0} aria-label="New timer">
        <TimerForm
          project={project}
          settings={{ cron: "0 * * * *", prompt: "", repository: null, secrets: [] }}
          submit="Add timer"
          onSave={(settings) => invoke<Timer>("add_timer", { project, ...settings }).then((t) => (timersChanged(), onOpen(t.id), null), String)}
        />
      </div>
    </div>
  );
}
