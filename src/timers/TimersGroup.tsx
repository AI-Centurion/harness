import { useSyncExternalStore } from "react";
import { usePoll, type View } from "../util";
import { TimerIcon } from "../icons";
import { Group } from "../project/Group";
import { FileButton } from "../project/FileButton";
import { subscribeTimers, type Timer, timerName, timersVersion } from "./timers";

type TimersGroupProps = { project: string; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void };

// The project's timers, each named by its prompt's first line, with a red count of its unread runs that need
// attention; + opens the form that adds one. Folded, the group shows a red dot while any timer has one.
export function TimersGroup({ project, open, rowKey, view, onView }: TimersGroupProps) {
  const reload = useSyncExternalStore(subscribeTimers, timersVersion);
  const [result, fetches, busy] = usePoll<Timer[]>("list_timers", "", open, 30000, undefined, undefined, reload);
  const timers = Array.isArray(result) ? result.filter((t) => t.project === project) : [];
  const current = view?.session === rowKey ? view.timer : undefined;
  return (
    <Group
      project={project}
      text="Timers"
      icon={<TimerIcon />}
      fetches={fetches}
      busy={busy}
      count={Array.isArray(result) ? timers.length : undefined}
      dot={timers.some((t) => t.unread > 0) ? "asking" : undefined}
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
              nested={false}
              current={current === t.id}
              onOpen={() => onView({ session: rowKey, timer: t.id, label: timerName(t) })}
              badge={<UnreadRuns n={t.unread} />}
            />
          </li>
        ))}
      </ul>
    </Group>
  );
}

// A red count of a timer's runs that need attention and that the user has not opened; nothing when none.
function UnreadRuns({ n }: { n: number }) {
  if (n <= 0) return null;
  const label = `${n} unread ${n === 1 ? "run needs" : "runs need"} attention`;
  return (
    <span className="waiting" role="img" aria-label={label} title={label}>
      {n}
    </span>
  );
}
