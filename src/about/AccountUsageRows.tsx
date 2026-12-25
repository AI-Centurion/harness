import { type CSSProperties, useCallback, useEffect, useRef, useState } from "react";
import { invoke, isRemote, poll } from "../transport";
import { type AccountUsage, AccountUsageCells, accountLabel } from "./AccountUsageCells";
import { useChangedMark } from "./useChangedMark";
import { useCloseOnEscapeOrOutside } from "./useCloseOnEscapeOrOutside";

export { hourText } from "./AccountUsageCells";

// Above the version line: the account new sessions on Automatic start on, with its five-hour and weekly usage. Clicking
// it opens the other accounts above it; choosing one makes Automatic start new sessions on it.
export function AccountUsageRows() {
  const [rows, setRows] = useState<AccountUsage[]>([]);
  const [open, setOpen] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [changed, noteChange] = useChangedMark();
  const box = useRef<HTMLDivElement>(null);
  const load = useCallback(
    () =>
      poll<AccountUsage[]>("account_usage").then((list) => {
        setRows(list);
        noteChange(list.find((r) => r.active)?.changed_at ?? null);
      }),
    [noteChange],
  );
  useEffect(() => {
    const refresh = () => document.hidden || load().catch(() => {});
    refresh();
    const timer = setInterval(refresh, 30_000);
    return () => clearInterval(timer);
  }, [load]);
  useCloseOnEscapeOrOutside(open, box, setOpen);
  const active = rows.find((r) => r.active) ?? rows[0];
  if (!active) return null;
  const others = rows.filter((r) => r !== active);
  const select = (row: AccountUsage) =>
    invoke("select_claude_account", { name: row.account })
      .then(() => (setOpen(false), setError(null), load()))
      .catch((e) => setError(String(e)));
  const title = "Claude usage: the five-hour limit, then the weekly limit, and when each resets";
  if (isRemote)
    return (
      <div className="muted account-usage account-picker" title={title}>
        <div className="account-usage-row">
          <AccountUsageCells row={active} changed={changed} />
        </div>
      </div>
    );
  return (
    <div className="muted account-usage account-picker" ref={box}>
      {open && (
        <ul className="account-picker-list" aria-label="Accounts new sessions can start on">
          {others.map((r, i) => (
            // How many rows it flies past from the account in use.
            <li key={r.account} style={{ "--fly-rows": others.length - i } as CSSProperties}>
              <button
                className="account-usage-row"
                aria-disabled={r.unselectable_reason ? true : undefined}
                title={r.unselectable_reason ?? `Start new sessions on ${accountLabel(r.account)}`}
                onClick={() => r.unselectable_reason || void select(r)}
              >
                <AccountUsageCells row={r} />
              </button>
            </li>
          ))}
        </ul>
      )}
      {error && (
        <p className="account-picker-error" role="alert">
          {error}
        </p>
      )}
      <button
        className="account-usage-row"
        aria-expanded={open}
        title={open ? title : `${title}. Click to choose the account new sessions start on.`}
        onClick={() => (setOpen(!open), setError(null))}
      >
        <AccountUsageCells row={active} changed={changed} />
      </button>
    </div>
  );
}
