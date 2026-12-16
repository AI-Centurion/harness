// A held item's Cancel, which drops the note and puts the item back, and Send to triage.
export function HoldButtons({ note, sending, onCancel, onSend }: { note: string; sending: boolean; onCancel: () => void; onSend: () => void }) {
  return (
    <>
      <button disabled={sending} onClick={onCancel}>
        Cancel
      </button>
      <button disabled={!note.trim() || sending} onClick={onSend}>
        {sending ? "Sending…" : "Send to triage"}
      </button>
    </>
  );
}
