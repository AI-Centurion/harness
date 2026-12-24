import { type ReactNode } from "react";

// A question before something that cannot be undone, in a card, with the button that does it named `action`.
export function ConfirmRow(props: { question: ReactNode; action: string; busy?: boolean; onYes: () => void; onCancel: () => void }) {
  const { question, action, busy, onYes, onCancel } = props;
  return (
    <div className="settings-line settings-question">
      <span className="settings-line-name">{question}</span>
      <div className="settings-end">
        <button type="button" className="close" disabled={busy} onClick={onYes}>
          {action}
        </button>
        <button type="button" className="close" autoFocus disabled={busy} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </div>
  );
}
