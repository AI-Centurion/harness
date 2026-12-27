import { type Ref, useEffect, useState, useSyncExternalStore, type ReactNode } from "react";
import { collapsed, subscribeCollapsed, toggleGroup } from "../util";
import { Dot } from "../queue";
import { useFollowedValue } from "../follow/screenStates";
import { useOpenAsFilled } from "./useOpenAsFilled";

// The state of a pull request's CI checks, in the agent marks' column; a blank of the same width
// when it has none but another pull request in the list has a mark, so the titles line up.
// The wave's timing: each letter's lightening lasts WAVE_MS (as .wave span in styles.css) and
// starts WAVE_STEP after the one before.
const WAVE_MS = 300;
const WAVE_STEP = 25;

// A panel group: a heading that collapses its contents when clicked. Each fetch start bumps `fetches`,
// which remounts the letters so they play one whole wave, lightening in turn; if the fetch is still
// `busy` 2 s after the wave ends, a spinner shows until it finishes. Collapsed, neither plays, and
// expanding plays one pass. Screen readers get the words from the label. Collapsed, the group is only a
// small button with its icon and `count`, the rows it hides (undefined while the list is not loaded yet),
// which the panel's styles move to a row at its foot; a red or blue `dot` follows the count. `waiting`, how
// many rows wait for the user, is a red count after the heading's words, and takes the dot's place while collapsed.
// `headRef` gets the heading, or the small button while collapsed. A shut group of a new project opens, animated, when
// its rows arrive after the project's first context is added (useOpenAsFilled).
export function Group({
  project,
  text,
  icon,
  fetches,
  busy,
  count,
  dot,
  waiting,
  action,
  headRef,
  children,
}: {
  project: string;
  text: string;
  icon: ReactNode;
  fetches: number;
  busy: boolean;
  count: number | undefined;
  dot?: "asking" | "blocked" | "ready" | "unread";
  // `label` says what is counted, such as "2 timers with unread runs"; nothing shows for a count of 0.
  waiting?: { count: number; label: string };
  // A button right after the heading's words, such as Important files' +.
  action?: ReactNode;
  headRef?: Ref<HTMLElement>;
  children: ReactNode;
}) {
  const key = `${project}/${text}`;
  const shut = useFollowedValue(`fold:${key}`, useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(key)), { ownerOnly: true });
  const { opened, holder } = useOpenAsFilled(project, text, count, shut);
  const [slow, setSlow] = useState(false);
  useEffect(() => {
    setSlow(false);
    if (shut || !busy) return;
    const timer = setTimeout(() => setSlow(true), WAVE_MS + WAVE_STEP * (text.length - 1) + 2000);
    return () => clearTimeout(timer);
  }, [fetches, busy, shut, text]);
  const shownWaiting = waiting && waiting.count > 0 ? waiting : undefined;
  if (shut) {
    const label = [text, count !== undefined && `${count} hidden`, shownWaiting?.label, dot && (dot === "unread" ? "something here changed" : "something here is waiting for you")].filter(Boolean).join(", ");
    return (
      <button ref={headRef as Ref<HTMLButtonElement>} className="shut" aria-label={label} title={label} aria-expanded={false} onClick={() => toggleGroup(key)}>
        {icon}
        {(count !== undefined || dot || shownWaiting) && (
          <span aria-hidden="true">
            {count}
            {dot && <Dot kind={dot} />}
            {shownWaiting && <span className="waiting">{shownWaiting.count}</span>}
          </span>
        )}
      </button>
    );
  }
  const group = (
    <>
      <h3 ref={headRef as Ref<HTMLHeadingElement>}>
        {icon}
        <button aria-label={text} aria-expanded onClick={() => toggleGroup(key)}>
          <span key={fetches} className="wave" aria-hidden="true">
            {[...text].map((c, i) => (
              <span key={i} style={{ animationDelay: `${i * WAVE_STEP}ms` }}>
                {c}
              </span>
            ))}
          </span>
        </button>
        {shownWaiting && (
          <span className="waiting" role="img" aria-label={shownWaiting.label} title={shownWaiting.label}>
            {shownWaiting.count}
          </span>
        )}
        {action}
        {slow && <span className="spinner" role="status" aria-label={`Loading ${text.toLowerCase()}`} />}
      </h3>
      {children}
    </>
  );
  // A group that opened as its project filled keeps its holder while open, so its rows do not remount when the opening ends.
  return opened ? (
    <div ref={holder} className="opened-as-filled">
      {group}
    </div>
  ) : (
    group
  );
}
