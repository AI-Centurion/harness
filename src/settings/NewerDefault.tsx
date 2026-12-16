// The default that came with an update, below the user's own copy, with the choice between them.
export function NewerDefault({ what, text, useNew, keep }: { what: string; text: string; useNew: () => void; keep: () => void }) {
  return (
    <>
      <div className="settings-row">
        <span>An update to Harness brought a new default for {what}. You have changed your copy above, so it was kept. The new default:</span>
      </div>
      <textarea className="rules" aria-label="The new default" readOnly spellCheck={false} value={text} />
      <div className="settings-row">
        <button className="close" onClick={useNew}>
          Use the new default
        </button>
        <button className="close" onClick={keep}>
          Keep mine
        </button>
      </div>
    </>
  );
}
