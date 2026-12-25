// One account's line in the sidebar's usage list: the arrow on the account in use, its name, and its five-hour and weekly
// usage, each with when it resets over a thin bar.

// One account's limits, from account_usage in usage_watch.rs: [percent used, reset time] for the five-hour window,
// then the weekly one; null when not reported yet or already reset.
// active: the account Automatic starts new sessions on now; changed_at: on it, when Automatic changed to it, in
// seconds; unselectable_reason: why it cannot be selected, null when it can.
export type AccountUsage = {
  account: string;
  windows: [[number, number] | null, [number, number] | null];
  active: boolean;
  changed_at: number | null;
  unselectable_reason: string | null;
};

// "7pm", or "7:30pm" off the hour.
export const hourText = (d: Date) =>
  `${d.getHours() % 12 || 12}${d.getMinutes() ? `:${String(d.getMinutes()).padStart(2, "0")}` : ""}${d.getHours() < 12 ? "am" : "pm"}`;
// "4th".
const dayText = (n: number) => `${n}${[11, 12, 13].includes(n % 100) ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`;

export const accountLabel = (account: string) => (account === "@main" ? "Main" : account);

function UsageCell({ window, weekly, label }: { window: [number, number] | null; weekly: boolean; label: string }) {
  if (!window)
    return (
      <span className="account-usage-cell" role="group" aria-label={`${label}: no figures yet`}>
        {"\u00a0"}
        <span className="account-usage-bar" />
      </span>
    );
  const [used, resets] = window;
  const d = new Date(resets * 1000);
  const when = weekly ? `${dayText(d.getDate())} ${hourText(d)}` : hourText(d);
  const pct = Math.min(100, Math.round(used));
  return (
    <span className="account-usage-cell" role="group" aria-label={`${label}: ${pct}% used, resets ${when}`}>
      {when}
      <span className="account-usage-bar">
        <span style={{ width: `${pct}%` }} />
      </span>
    </span>
  );
}

// `changed`: Automatic changed to this account in the last two minutes.
export function AccountUsageCells({ row, changed = false }: { row: AccountUsage; changed?: boolean }) {
  const name = accountLabel(row.account);
  return (
    <>
      <span className="account-usage-arrow" aria-hidden="true">
        {row.active ? "→" : ""}
      </span>
      <span className="account-usage-name">
        {name}
        {row.active && <span className="sr-only">, new sessions start here</span>}
        {changed && (
          <span className="account-usage-changed" title="New sessions changed to this account in the last 2 minutes">
            <span className="sr-only">, changed in the last 2 minutes</span>
          </span>
        )}
      </span>
      <UsageCell window={row.windows[0]} weekly={false} label={`${name}, five-hour limit`} />
      <UsageCell window={row.windows[1]} weekly label={`${name}, weekly limit`} />
    </>
  );
}
