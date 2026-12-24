// The queue while Archive is open: one row that brings its tickets back.
export function QueueReopenRow({ onReopen }: { onReopen: () => void }) {
  return (
    <h2 className="queue-reopen">
      <button aria-expanded={false} onClick={onReopen}>
        Queue
      </button>
    </h2>
  );
}
