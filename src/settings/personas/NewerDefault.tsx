// The default that came with an update, below the user's own copy, with the choice between them.
export function NewerDefault({ text, useNew, keep }: { text: string; useNew: () => void; keep: () => void }) {
  return (
    <div className="settings-field-text">
      <p className="settings-note">An update to Harness brought a new default for this persona. Yours, above, was kept. The new default:</p>
      <textarea aria-label="The new default" readOnly spellCheck={false} value={text} />
      <div className="settings-buttons">
        <button className="close" onClick={useNew}>
          Use the new default
        </button>
        <button className="close" onClick={keep}>
          Keep mine
        </button>
      </div>
    </div>
  );
}
