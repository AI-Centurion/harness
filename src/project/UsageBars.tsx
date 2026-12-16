const usagePercent = (u: number) => (u === 0 ? "none" : u < 1 ? "less than 1%" : `about ${Math.round(u)}%`);
const usageText = ([fiveHour, week]: [number, number]) =>
  `Estimated use by this project: ${usagePercent(fiveHour)} of the Claude account's 5-hour limit and ${usagePercent(week)} of its weekly limit`;

// The project's estimated share of the Claude account's 5-hour and weekly limits, as two bars; nothing without one.
export function UsageBars({ usage }: { usage: [number, number] | null }) {
  if (!usage) return null;
  return (
    <div className="usage-bars" role="img" aria-label={usageText(usage)} title={usageText(usage)}>
      {usage.map((u, i) => (
        <div key={i}>
          <span style={{ width: `${Math.min(100, u)}%` }} />
        </div>
      ))}
    </div>
  );
}
