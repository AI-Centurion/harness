import { useSyncExternalStore } from "react";
import { usePoll, type View } from "../util";
import { TimerIcon } from "../icons";
import { Group } from "../project/Group";
import { FileButton } from "../project/FileButton";
import { Dot } from "../queue";
import { useGitHubTimerResults } from "./githubResults";
import { TimerStatusLine } from "./TimerStatusLine";
import { subscribeTimers, type Timer, timerName, timersVersion } from "./timers";

type TimersGroupProps = { project: string; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void };

// The project's timers, each named by its prompt's first line, with a red dot while it has unread runs; +
// opens the form that adds one. The heading, open or folded, counts the timers with a dot, not their runs.
export function TimersGroup({ project, open, rowKey, view, onView }: TimersGroupProps) {
  const reload = useSyncExternalStore(subscribeTimers, timersVersion);
  const [result, fetches, busy] = usePoll<Timer[]>("list_timers", "", open, 30000, undefined, undefined, reload);
  const timers = Array.isArray(result) ? result.filter((t) => t.project === project) : [];
  const results = useGitHubTimerResults(project, open && timers.some((t) => t.repository), reload);
  const unread = timers.filter((t) => t.unread > 0).length;
  const current = view?.session === rowKey ? view.timer : undefined;
  return (
    <Group
      project={project}
      text="Timers"
      icon={<TimerIcon />}
      fetches={fetches}
      busy={busy}
      count={Array.isArray(result) ? timers.length : undefined}
      waiting={{ count: unread, label: `${unread} ${unread === 1 ? "timer" : "timers"} with unread runs` }}
      action={
        <button className="add" aria-label="Add a timer" title="Add a timer" onClick={() => onView({ session: rowKey, timer: "new", label: "New timer" })}>
          +
        </button>
      }
    >
      <ul>
        {typeof result === "string" && <li className="error">{result}</li>}
        {timers.map((t) => (
          <li key={t.id} title={t.cron}>
            <FileButton
              label={timerName(t)}
              current={current === t.id}
              onOpen={() => onView({ session: rowKey, timer: t.id, label: timerName(t) })}
              dot={t.unread > 0 && <Dot kind="asking" label="Unread runs" />}
            />
            <TimerStatusLine timer={t} results={Array.isArray(results) ? results.find((r) => r.timer === t.id) : undefined} />
          </li>
        ))}
      </ul>
    </Group>
  );
}
