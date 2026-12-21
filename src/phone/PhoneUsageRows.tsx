import { useEffect, useState } from "react";
import { poll } from "../transport";
import { hourText } from "../about/AccountUsageRows";

// One paired phone's bytes through the relay today, from phone_usage in src-tauri/src/remote/usage.rs. resetsAt: the
// next midnight UTC, in Unix seconds, when the relay's count starts again.
export type PhoneUsage = { name: string; bytes: number; quota: number; resetsAt: number };

const POLL_MS = 60_000;

// "312 MB".
const sizeText = (bytes: number) =>
  bytes >= 1e9 ? `${(bytes / 1e9).toFixed(1)} GB` : bytes >= 1e6 ? `${Math.round(bytes / 1e6)} MB` : `${Math.round(bytes / 1e3)} kB`;

// Under the Claude accounts: one row per paired phone with its share of the relay's daily allowance as a blue bar,
// and the local time that resets, laid out like the account rows. Nothing without a paired phone.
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
    <div className="muted account-usage">
      {rows.map((r, i) => {
        const pct = Math.min(100, Math.round((r.bytes / r.quota) * 100));
        const when = hourText(new Date(r.resetsAt * 1000));
        const label = `${r.name}: ${sizeText(r.bytes)} of the relay's ${sizeText(r.quota)} daily allowance used (${pct}%), resets ${when}`;
        return (
          <div key={i} className="account-usage-row">
            <span aria-hidden="true" />
            <span className="account-usage-name">{r.name}</span>
            <div className="account-usage-cell" role="group" aria-label={label} title={label}>
              {when}
              <div className="account-usage-bar">
                <span style={{ width: `${pct}%` }} />
              </div>
            </div>
            <span className="account-usage-cell" />
          </div>
        );
      })}
    </div>
  );
}
