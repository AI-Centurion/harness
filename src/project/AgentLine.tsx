import { type ReactNode, type Ref } from "react";

// A session or agent line in the sidebar; the name truncates, the marks do not. An agent's persona, model
// and tokens sit after its name on the top row.
export function AgentLine({
  name,
  title,
  working,
  fable,
  intent,
  waiting,
  waitingLabel = "Waiting for an agent",
  selected,
  expanded,
  onSelect,
  icon,
  kind,
  mark,
  dot,
  onDoubleClick,
  lineRef,
}: {
  name: string;
  // Shown on hover, for when the name is not the full label.
  title?: string;
  working: boolean;
  // What it is doing, in a few words; shown only while it works.
  intent?: string;
  fable?: boolean;
  waiting?: boolean;
  // What the hourglass says it waits for.
  waitingLabel?: string;
  selected: boolean;
  // Whether the panel under a session line is open; left out for agent lines.
  expanded?: boolean;
  onSelect: () => void;
  icon?: ReactNode;
  // Before the state mark: what kind of agent the row is.
  kind?: ReactNode;
  // Replaces the state mark, for a folder with no Claude session.
  mark?: ReactNode;
  dot?: ReactNode;
  onDoubleClick?: () => void;
  // The row's button, for putting focus back on it.
  lineRef?: Ref<HTMLButtonElement>;
}) {
  return (
    <button
      ref={lineRef}
      className="line"
      aria-current={selected ? "true" : undefined}
      aria-expanded={expanded}
      onClick={onSelect}
      onDoubleClick={onDoubleClick}
    >
      {dot && <span className="gutter">{dot}</span>}
      {kind}
      {mark ?? (working ? null : waiting ? (
        <span className="hourglass" role="img" aria-label={waitingLabel}>
          ⏳
        </span>
      ) : (
        <span className="orb" role="img" aria-label="Ready" />
      ))}
      <span className="label">
        <span className="top">
          <span className="who" title={title}>{name}</span>
        </span>
        {/* An idle agent's intent is stale, so the grey line shows only while it works. */}
        {working && (
          <span className="step">
            {!mark && <span className="spinner" role="img" aria-label="Working" />}
            <span className="intent" title={intent}>
              {intent ?? "Working"}
            </span>
          </span>
        )}
      </span>
      {fable && (
        <span className="fable" role="img" aria-label="Fable">
          🧠
        </span>
      )}
      {icon}
    </button>
  );
}
