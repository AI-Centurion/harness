import { type ReactNode } from "react";
import { newShortcut } from "../newShortcut";
import { TALK_HINT } from "../../queue";
import { isReadOnly, useMe } from "../../sharing";
import { SettingsIcon } from "../../settings/window/SettingsIcon";
import { ReadOnlyChip } from "../../readonly";
import { QUALITY_HELP, QualityLabel } from "./QualityLabel";

// onTalk: opens the New chat dialog. showShortcut: New chat shows its keyboard shortcut. busy: a command runs on the project, so the Production switch does nothing until it
// ends; aria-disabled, not disabled, so the switch keeps focus.
export type AskProps = { onTalk: () => void; showShortcut: boolean; production: boolean; busy: boolean; onToggleProduction: () => void };

// The selected project's name, its Chat button and the Production switch, over every view of the
// project (the phone layout hides the row for AskMenu).
// On wide windows the buttons that reopen a closed sidebar (start) or queue (end) sit on this row too.
export function AskControls({ name, onTalk, showShortcut, production, busy, onToggleProduction, start, end }: AskProps & { name: string; start: ReactNode; end: ReactNode }) {
  const readOnly = isReadOnly(useMe());
  return (
    <div className="ask-bar" role="group" aria-label="Chat and production quality" data-tauri-drag-region>
      {start}
      <strong className="ask-project">{name}</strong>
      {readOnly && <ReadOnlyChip />}
      <button className="ask-open" title={`${TALK_HINT} (${newShortcut(true)})`} onClick={onTalk}>
        New chat
        {showShortcut && <span className="shortcut-hint" aria-hidden="true">{newShortcut(true)}</span>}
      </button>
      <div className="quality-row">
        <button role="switch" className="quality-switch" aria-checked={production} aria-disabled={busy || undefined} aria-label="Production quality" aria-describedby="quality-help-bar" onClick={() => !busy && onToggleProduction()}>
          <QualityLabel production={production} />
        </button>
        <button className="help" aria-label="What does this switch do?" aria-describedby="quality-help-bar">
          <SettingsIcon name="info" />
        </button>
        <span id="quality-help-bar" role="tooltip" className="tip">
          {QUALITY_HELP}
        </span>
      </div>
      {end}
    </div>
  );
}
