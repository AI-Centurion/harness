import { DictatedTextarea } from "../dictation";
import { type Revision } from "./useRevision";

// A held item's box for what should change; Cmd or Ctrl with Enter sends it.
export function RevisionBox({ revision: { note, setNote, sending, send } }: { revision: Revision }) {
  return (
    <div className="brief-change">
      <label htmlFor="brief-note">What should change?</label>
      <DictatedTextarea id="brief-note" value={note} autoFocus readOnly={sending} onValue={setNote}
        onKeyDown={(e) => {
          if (e.key === "Enter" && (e.metaKey || e.ctrlKey) && !e.nativeEvent.isComposing) {
            e.preventDefault();
            send();
          }
        }}
      />
    </div>
  );
}
