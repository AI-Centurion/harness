// The path of the warning triangle, shown for a merge conflict, for failing checks and for a timer run's important error.
export const WARNING_PATH = "M6 1.5L11 10.5H1zM6 5v2.3M6 9h0";

// Green, amber, red and grey.
export type MarkTone = "passed" | "failed" | "danger" | "neutral";

// One 12-pixel stroked icon of a pull request's state, with a name for screen readers and a tooltip.
export function MarkIcon({ tone, label, tooltip, path }: { tone: MarkTone; label: string; tooltip: string; path: string }) {
  return (
    <svg className={`mark ${tone}`} viewBox="0 0 12 12" role="img" aria-label={label} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <title>{tooltip}</title>
      <path d={path} />
    </svg>
  );
}
