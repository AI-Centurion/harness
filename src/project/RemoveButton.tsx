import { TrashIcon } from "../icons";

// No command closes a pull request, removes a working tree or ends a session from here yet, so only the mocked back
// end shows the button.
const shown = location.pathname.endsWith("/mock.html");

// A row's trash button in the Work group.
export function RemoveButton({ label }: { label: string }) {
  if (!shown) return null;
  return (
    <button className="remove trash" aria-label={label} title={label}>
      <TrashIcon />
    </button>
  );
}
