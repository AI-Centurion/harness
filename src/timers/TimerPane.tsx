import { useEffect, useState } from "react";
import { openLink } from "../about/links";
import { Markdown } from "../markdown";
import { invoke } from "../transport";
import { plainCron, shortTime, type Timer, timerName, timersChanged } from "./timers";
import { GitHubTimerState } from "./GitHubTimerState";
import { NewTimerPane } from "./NewTimerPane";
import { TimerForm } from "./TimerForm";
import { TimerRuns } from "./TimerRuns";
import { StartChatButton } from "../StartChatButton";

type TimerPaneProps = {
  project: string;
  // The timer's id, or "new" for the form that adds one.
  id: number | "new";
  // Starts a conversation in the project with `text`; false when it could not.
  onChat: (text: string) => Promise<boolean>;
  // Shows the conversation of queue item `item`.
  onRun: (item: number) => void;
  // Shows timer `id`, or, with null, leaves the pane once its timer is deleted.
  onOpen: (id: number | null) => void;
};

// A timer: its cron string in plain words, its prompt folded under Details, its runs, and the buttons that edit,
// pause and delete it. A deleted timer that a repository's workflow still fires stays, without the buttons.
export function TimerPane({ project, id, onChat, onRun, onOpen }: TimerPaneProps) {
  const [timer, setTimer] = useState<Timer | string | null>(null);
  const [editing, setEditing] = useState(false);
  const [deleting, setDeleting] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    if (id === "new") return;
    let stopped = false;
    const load = () =>
      invoke<Timer[]>("list_timers").then(
        (all) => !stopped && setTimer(all.find((t) => t.id === id) ?? `There is no timer ${id}.`),
        (e) => !stopped && setTimer(String(e)),
      );
    load();
    const poll = setInterval(load, 30000);
    return () => {
      stopped = true;
      clearInterval(poll);
    };
  }, [id]);

  if (id === "new") return <NewTimerPane project={project} onOpen={onOpen} />;
  if (timer === null) return <p className="muted">Loading…</p>;
  if (typeof timer === "string") return <p className="muted">{timer}</p>;

  // Saves the change the server answered with, so the pane and the sidebar show it.
  const changed = (t: Timer) => (setTimer(t), timersChanged(), null);
  const pause = () => invoke<Timer>("pause_timer", { id, paused: !timer.paused }).then(changed).then(() => setError(null), (e) => setError(String(e)));
  // Answers with the timer while a repository's workflow may still fire it.
  const remove = () => invoke<Timer | null>("delete_timer", { id }).then((kept) => (kept ? (setDeleting(false), changed(kept)) : (timersChanged(), onOpen(null))), (e) => setError(String(e)));

  return (
    <div className="pane timer-view">
      <header className="diff-head">
        <h2>{timerName(timer)}</h2>
        <div className="actions">
          <StartChatButton text={timerChatText(timer)} onChat={onChat} />
          {!timer.removed && (
            <>
              {!editing && <button onClick={() => setEditing(true)}>Edit</button>}
              <button onClick={pause}>{timer.paused ? "Resume" : "Pause"}</button>
              {deleting ? (
                <>
                  <button onClick={() => setDeleting(false)}>Keep</button>
                  <button className="primary" onClick={remove}>
                    Delete timer
                  </button>
                </>
              ) : (
                <button onClick={() => setDeleting(true)}>Delete</button>
              )}
            </>
          )}
        </div>
      </header>
      <div className="log" tabIndex={0} aria-label={`Timer ${timer.id}`}>
        {error && <p className="error">{error}</p>}
        {editing && !timer.removed ? (
          <TimerForm
            project={project}
            settings={{ cron: timer.cron, prompt: timer.prompt, repository: timer.repository, secrets: timer.secrets }}
            submit="Save"
            onSave={(settings) => invoke<Timer>("update_timer", { id, ...settings }).then((t) => (setEditing(false), changed(t)), String)}
            onCancel={() => setEditing(false)}
          />
        ) : (
          <>
            <p>
              <code>{timer.cron}</code> {plainCron(timer.cron)}
            </p>
            <p className="muted">{timerTimes(timer)}</p>
            <GitHubTimerState timer={timer} />
            <details className="timer-details">
              <summary>Details</summary>
              <Markdown text={timer.prompt} />
            </details>
          </>
        )}
        {timer.repository && (
          <>
            <h3>Runs on GitHub</h3>
            <a href={`https://github.com/${timer.repository}/actions/workflows/claude-timers.yml`} onClick={openLink}>
              Open the runs on GitHub
            </a>
          </>
        )}
        {(!timer.repository || timer.last_fired) && (
          <>
            <h3>{timer.repository ? "Earlier runs on this Mac" : "Runs"}</h3>
            <TimerRuns project={project} timer={timer.id} onChat={onChat} onRun={onRun} />
          </>
        )}
      </div>
    </div>
  );
}

// When the timer runs next and ran last. The Mac knows neither of a timer on GitHub in another time zone than its own.
function timerTimes(t: Timer) {
  const next = t.next_fire ? `Next run ${shortTime(t.next_fire)}.` : "";
  const last = t.repository ? "" : `Last run ${shortTime(t.last_fired)}.`;
  return `${t.paused ? "Paused." : next} ${last}`.trim();
}

// What a chat about a timer starts with: its name, its schedule and the prompt each run gets.
const timerChatText = (t: Timer) => `About the Harness timer "${timerName(t)}", which runs on the schedule ${t.cron}${plainCron(t.cron) ? ` (${plainCron(t.cron)})` : ""} with this prompt:\n\n${t.prompt}`;
