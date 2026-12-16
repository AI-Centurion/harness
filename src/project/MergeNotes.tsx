export function MergeNotes({ notes, onDismiss }: { notes: string[]; onDismiss: (i: number) => void }) {
  return notes.map((n, i) => (
    <p key={i} className="muted">
      {n}{" "}
      <button className="close" onClick={() => onDismiss(i)}>
        Dismiss
      </button>
    </p>
  ));
}
