import { useEffect, useState } from "react";
import { poll } from "../transport";

// One paired phone's bytes through the relay today, from phone_usage in src-tauri/src/remote/usage.rs. resetsAt: the
// next midnight UTC, in Unix seconds, when the relay's count starts again.
export type PhoneUsage = { name: string; bytes: number; quota: number; resetsAt: number };

const POLL_MS = 60_000;

// "312 MB".
const sizeText = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${Math.round(bytes / 1e6)} MB` : `${Math.round(bytes / 1e3)} kB`;

// "5h", or "40m" under an hour.
export const resetsIn = (resetsAt: number, now = Date.now()) => {
  const minutes = Math.max(0, Math.ceil((resetsAt * 1000 - now) / 60_000));
  return minutes < 60 ? `${minutes}m` : `${Math.round(minutes / 60)}h`;
};

// Under the Claude accounts: one row per paired phone with its share of the relay's daily allowance as a blue bar,
// and when that resets. Nothing without a paired phone.
export function PhoneUsageRows() {
  const [rows, setRows] = useState<PhoneUsage[]>([]);
  useEffect(() => {
    const load = () => document.hidden || poll<PhoneUsage[]>("phone_usage").then(setRows, () => {});
    load();
    const timer = setInterval(load, POLL_MS);
    return () => clearInterval(timer);
  }, []);
  if (!rows.length) return null;
  return (
    <div className="muted account-usage phone-usage">
      {rows.map((r, i) => {
        const pct = Math.min(100, Math.round((r.bytes / r.quota) * 100));
        const label = `${r.name}: ${sizeText(r.bytes)} of the relay's ${sizeText(r.quota)} daily allowance used (${pct}%)`;
        return (
          <div key={i} className="phone-usage-row">
            <span className="account-usage-name">{r.name}</span>
            <div className="account-usage-bar" role="img" aria-label={label} title={label}>
              <span style={{ width: `${pct}%` }} />
            </div>
            <span className="account-usage-cell">resets in {resetsIn(r.resetsAt)} (midnight UTC)</span>
          </div>
        );
      })}
    </div>
  );
}
