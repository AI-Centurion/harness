import { type CSSProperties, type ReactNode, useId } from "react";
import { SettingsIcon, type SettingsIconName } from "./SettingsIcon";

// A color of the theme, by its variable's name.
export type Tone = "accent" | "agent-say" | "error" | "muted" | "ok" | "pr" | "series-1" | "series-2" | "series-3" | "tok-built-in";
export const toneStyle = (tone: Tone) => ({ "--tone": `var(--${tone})` }) as CSSProperties;

// One subject on a settings page: its icon and title, `help` right after the title, `end` at the end of that line,
// and its rows below. `waiting` dims the heading of a card that something else must be set up for first.
export function SettingsCard(props: {
  icon: SettingsIconName;
  tone: Tone;
  title: string;
  titleId?: string;
  help?: ReactNode;
  end?: ReactNode;
  waiting?: boolean;
  children?: ReactNode;
}) {
  const ownId = useId();
  const { icon, tone, title, titleId = ownId, help, end, waiting, children } = props;
  return (
    <section className="settings-card" data-waiting={waiting || undefined} aria-labelledby={titleId}>
      <div className="settings-card-head">
        <span className="settings-card-icon" style={toneStyle(tone)}>
          <SettingsIcon name={icon} size={18} />
        </span>
        <h4 id={titleId}>{title}</h4>
        {help}
        {end && <div className="settings-end">{end}</div>}
      </div>
      {children}
    </section>
  );
}

// Rows with no heading of their own, under `title` when they need one.
export function SettingsRows({ title, children }: { title?: string; children: ReactNode }) {
  return (
    <>
      {title && <h4 className="settings-rows-title">{title}</h4>}
      <section className="settings-card settings-rows" aria-label={title}>
        {children}
      </section>
    </>
  );
}

// Free content in a card, such as a text box or a form.
export const SettingsCardBody = ({ children }: { children: ReactNode }) => <div className="settings-card-body">{children}</div>;
