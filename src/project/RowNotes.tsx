// What shows under a project's row: the error of its last action.
export function RowNotes({ errorId, error }: { errorId: string; error: string | null }) {
  return (
    <>
      {error && (
        <p id={errorId} className="error">
          {error}
        </p>
      )}
    </>
  );
}
