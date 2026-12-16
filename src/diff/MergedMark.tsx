// In place of ChecksMark on a pull request merged into its parent's branch: two branches joining.
export function MergedMark() {
  return (
    <svg className="mark merged" viewBox="0 0 12 12" role="img" aria-label="Merged" fill="none" stroke="currentColor" strokeWidth="1.4" strokeLinecap="round" strokeLinejoin="round">
      <title>Merged into its parent pull request</title>
      <circle cx="3" cy="2.2" r="1.3" />
      <circle cx="3" cy="9.8" r="1.3" />
      <circle cx="9" cy="6" r="1.3" />
      <path d="M3 3.5v5M3 3.5c0 2.5 2.5 2.5 4.7 2.5" />
    </svg>
  );
}
