export function MergedNote({ note, onClose }: { note: string; onClose: () => void }) {
  return (
    <p className="muted">
      This pull request was merged. {note}{" "}
      {note && (
        <button className="close" onClick={onClose}>
          Close
        </button>
      )}
    </p>
  );
}
