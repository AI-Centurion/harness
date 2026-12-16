// One item of a project's actions menu. While `busy` it is aria-disabled and a click does nothing.
export function MenuAction({ label, busy, onChoose }: { label: string; busy: boolean; onChoose: () => void }) {
  return (
    <button role="menuitem" tabIndex={-1} aria-disabled={busy || undefined} onClick={() => !busy && onChoose()}>
      {label}
    </button>
  );
}
