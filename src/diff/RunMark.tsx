export type RunResult = "running" | "passed" | "failed" | "skipped" | "cancelled";

// One check's mark on the pull request page, labelled with the check's name and result.
export function RunMark({ name, result }: { name: string; result: RunResult }) {
  const label = `${name}: ${result}`;
  if (result === "running") return <span className="spinner" role="img" aria-label={label} title={label} />;
  const path = {
    passed: "M2 6.5l2.8 2.8L10 3",
    failed: "M6 1.5L11 10.5H1zM6 5v2.3M6 9h0",
    cancelled: "M3 3l6 6M9 3l-6 6",
    skipped: "M6 1.5a4.5 4.5 0 1 0 0 9a4.5 4.5 0 1 0 0-9M2.8 9.2l6.4-6.4",
  }[result];
  return (
    <svg className={`mark ${result}`} viewBox="0 0 12 12" role="img" aria-label={label} fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round" strokeLinejoin="round">
      <title>{label}</title>
      <path d={path} />
    </svg>
  );
}
