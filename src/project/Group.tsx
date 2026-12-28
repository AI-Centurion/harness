import { type Ref, useSyncExternalStore, type ReactNode } from "react";
import { collapsed, subscribeCollapsed, toggleGroup } from "../util";
import { useFollowedValue } from "../follow/screenStates";
import { FoldedGroup, type GroupDot } from "./FoldedGroup";
import { HeadingWave, useSlowFetch } from "./headingWave";
import { useOpenAsFilled } from "./useOpenAsFilled";

// A panel group: a heading that collapses its contents when clicked. Each fetch start bumps `fetches`,
// which remounts the letters so they play one whole wave, lightening in turn; if the fetch is still
// `busy` 2 s after the wave ends, a spinner shows until it finishes. Collapsed, neither plays, and
// expanding plays one pass. Screen readers get the words from the label. Collapsed, the group is only a
// small button with its icon and `count`, the rows it hides (undefined while the list is not loaded yet),
// which the panel's styles move to a row at its foot; a red or blue `dot` follows the count. `waiting`, how
// many rows wait for the user, is a red count after the heading's words, and takes the dot's place while collapsed.
// `headRef` gets the heading, or the small button while collapsed.
export function Group({
  project,
  text,
  icon,
  fetches,
  busy,
  count,
  dot,
  waiting,
  warning,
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
  dot?: GroupDot;
  // `label` says what is counted, such as "2 timers with unread runs"; nothing shows for a count of 0.
  waiting?: { count: number; label: string };
  // A mark after the heading's words that also shows while collapsed, such as PrErrorsWarning; it renders nothing while
  // there is nothing to warn of.
  warning?: ReactNode;
  // A button right after the heading's words, such as Important files' +.
  action?: ReactNode;
  headRef?: Ref<HTMLElement>;
  children: ReactNode;
}) {
  const key = `${project}/${text}`;
  const shut = useFollowedValue(`fold:${key}`, useSyncExternalStore(subscribeCollapsed, () => collapsed.includes(key)), { ownerOnly: true });
  const { opened, holder } = useOpenAsFilled(project, text, count, shut);
  const slow = useSlowFetch(fetches, busy, shut, text);
  const shownWaiting = waiting && waiting.count > 0 ? waiting : undefined;
  if (shut) {
    return <FoldedGroup text={text} icon={icon} count={count} dot={dot} waiting={shownWaiting} warning={warning} headRef={headRef as Ref<HTMLButtonElement>} onUnfold={() => toggleGroup(key)} />;
  }
  const group = (
    <>
      <h3 ref={headRef as Ref<HTMLHeadingElement>}>
        {icon}
        <button aria-label={text} aria-expanded onClick={() => toggleGroup(key)}>
          <HeadingWave key={fetches} text={text} />
        </button>
        {shownWaiting && (
          <span className="waiting" role="img" aria-label={shownWaiting.label} title={shownWaiting.label}>
            {shownWaiting.count}
          </span>
        )}
        {warning}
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
