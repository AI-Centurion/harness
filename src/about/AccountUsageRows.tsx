import { useEffect, useState } from "react";
import { poll } from "../transport";

// One Claude account's limits, from account_usage in main.rs: [percent used, reset time] for the five-hour window,
// then the weekly one; null when not reported yet or already reset.
// active: the account Automatic starts new sessions on now.
type AccountUsage = { account: string; windows: [[number, number] | null, [number, number] | null]; active: boolean };

// "7pm", or "7:30pm" off the hour.
export const hourText = (d: Date) =>
  `${d.getHours() % 12 || 12}${d.getMinutes() ? `:${String(d.getMinutes()).padStart(2, "0")}` : ""}${d.getHours() < 12 ? "am" : "pm"}`;
// "4th".
const dayText = (n: number) => `${n}${[11, 12, 13].includes(n % 100) ? "th" : ["th", "st", "nd", "rd"][n % 10] ?? "th"}`;

// Above the version line: one row per Claude account with its five-hour and weekly usage, when each resets, and a 2px
// bar per figure.
export function AccountUsageRows() {
  const [rows, setRows] = useState<AccountUsage[]>([]);
  useEffect(() => {
    const load = () => document.hidden || poll<AccountUsage[]>("account_usage").then(setRows, () => {});
    load();
    const timer = setInterval(load, 30_000);
    return () => clearInterval(timer);
  }, []);
  if (!rows.length) return null;
  const cell = (w: [number, number] | null, weekly: boolean, label: string) => {
    if (!w)
      return (
        <div className="account-usage-cell" role="group" aria-label={`${label}: no figures yet`}>
          {"\u00a0"}
          <div className="account-usage-bar" />
        </div>
      );
    const [used, resets] = w;
    const d = new Date(resets * 1000);
    const when = weekly ? `${dayText(d.getDate())} ${hourText(d)}` : hourText(d);
    const pct = Math.min(100, Math.round(used));
    return (
      <div className="account-usage-cell" role="group" aria-label={`${label}: ${pct}% used, resets ${when}`}>
        {when}
        <div className="account-usage-bar">
          <span style={{ width: `${pct}%` }} />
        </div>
      </div>
    );
  };
  return (
    <div className="muted account-usage" title="Claude usage: the five-hour limit, then the weekly limit, and when each resets">
      {rows.map((r) => {
        const name = r.account === "@main" ? "Main" : r.account;
        return (
          <div key={r.account} className="account-usage-row">
            <span aria-hidden="true">{r.active ? "→" : ""}</span>
            <span className="account-usage-name">
              {name}
              {r.active && <span className="sr-only">, new sessions start here</span>}
            </span>
            {cell(r.windows[0], false, `${name}, five-hour limit`)}
            {cell(r.windows[1], true, `${name}, weekly limit`)}
          </div>
        );
      })}
    </div>
  );
}
