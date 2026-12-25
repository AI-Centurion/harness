// The sidebar's account usage list: in busy-queue, the main login in use, "work" selectable and "nights" at its switch
// threshold; the other scenarios list none. Selecting an account makes it the one in use, changed now.
import type { AccountUsage } from "../about/AccountUsageCells";

type Args = Record<string, unknown>;

const HOUR = 3600;

// Seconds since 1970 an hour count after the clock `now`, in milliseconds.
const after = (now: number, hours: number) => Math.round(now / 1000) + hours * HOUR;

function usageRows(now: number): AccountUsage[] {
  const row = (account: string, five: number, weekly: number, unselectable_reason: string | null = null): AccountUsage => ({
    account,
    windows: [
      [five, after(now, 2)],
      [weekly, after(now, 4 * 24)],
    ],
    active: false,
    changed_at: null,
    unselectable_reason,
  });
  return [row("@main", 41, 58), row("work", 12, 30), row("nights", 96, 71, "At its switch threshold of 95%.")];
}

export function accountUsageAnswers(listed: boolean, now: number) {
  const rows = listed ? usageRows(now) : [];
  let active = "@main";
  let changedAt: number | null = null;
  return {
    account_usage: () =>
      rows.map((r) => ({ ...r, active: r.account === active, changed_at: r.account === active ? changedAt : null })),
    select_claude_account: (a: Args) => {
      const row = rows.find((r) => r.account === a.name);
      if (!row) throw `There is no account named ${a.name}.`;
      if (row.unselectable_reason) throw `${a.name} cannot be selected. ${row.unselectable_reason}`;
      if (row.account !== active) changedAt = Math.round(Date.now() / 1000);
      active = row.account;
    },
  };
}
