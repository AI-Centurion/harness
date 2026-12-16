// A persona's row while its deletion waits for the user's yes.
export function ConfirmPersonaDelete({ name, onDelete, onCancel }: { name: string; onDelete: () => void; onCancel: () => void }) {
  return (
    <>
      <span>Delete the persona {name || "with no name"}?</span>
      <span className="accounts-confirm">
        <button className="close" onClick={onDelete}>
          Delete
        </button>
        <button className="close" autoFocus onClick={onCancel}>
          Cancel
        </button>
      </span>
    </>
  );
}
