import { TrashIcon } from "../icons";

// A row's trash button in the WORK mockup. It does nothing yet: no command closes a pull request, removes a working
// tree or ends a session.
export function RemoveButton({ label }: { label: string }) {
  return (
    <button className="remove" aria-label={label} title={label}>
      <TrashIcon />
    </button>
  );
}
