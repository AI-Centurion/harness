export function RetryOrDelete({ error, busy, onRetry, onDelete }: { error: string | null; busy: boolean; onRetry: () => void; onDelete: () => void }) {
  return (
    <>
      {error && <p className="error">{error}</p>}
      <div className="queue-actions">
        <button disabled={busy} onClick={onRetry}>Retry</button>
        <button disabled={busy} onClick={onDelete}>Delete</button>
      </div>
    </>
  );
}
