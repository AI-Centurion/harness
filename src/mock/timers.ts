// The timer commands: in busy-queue the harness project has an hourly log check with a flagged run and a findings-only
// run, both unread, and a quiet one; and a paused nightly check with an unread findings-only run and a flagged run already
// seen. The other scenarios have none. Adding, changing, pausing and deleting change the list; Create ticket marks the
// finding; clicking an unread run marks it seen.
import { isUnread, type Timer, type TimerFinding, type TimerRun } from "../timers/timers";

type Args = Record<string, unknown>;

const timer = (over: Partial<Timer> & Pick<Timer, "id" | "cron" | "prompt">): Timer => ({
  project: "harness",
  paused: false,
  created: "2026-11-20T09:00:00Z",
  last_fired: "2026-12-01T11:00:00Z",
  next_fire: "2026-12-01T12:00:00Z",
  unread: 0,
  ...over,
});

export const TIMERS: Timer[] = [
  timer({
    id: 1,
    cron: "0 * * * *",
    prompt:
      "Hourly production health check. Read-only: never change the database.\n\n1. Run `harness-command logs --since 1h` and read the API's logs.\n2. These are normal, not issues:\n   - a few 401s from expired sign-ins;\n   - `canceling statement due to user request` lines.\n3. If nothing is wrong, answer \"no issues\".",
  }),
  timer({ id: 2, cron: "30 2 * * 1-5", prompt: "Look for slow queries from the night's batch jobs", paused: true, last_fired: "2026-11-28T02:30:00Z", next_fire: null }),
];

const finding = (id: number, run: number, text: string, ticket: number | null = null): TimerFinding => ({ id, run, text, created: "2026-12-01T11:00:00Z", ticket });
const run = (id: number, started: string, answer: string | null, findings: TimerFinding[] = [], seen = false): TimerRun => ({ id, started, queue_item: 40 + id, answer, findings, seen });

export const RUNS: Record<number, TimerRun[]> = {
  1: [
    run(3, "2026-12-01T11:00:00Z", "NEEDS ATTENTION: POST /login answered 500 eleven times.\n\n1. The session store timed out between 10:12 and 10:40.\n2. Should I look at the store's connection pool?", [
      finding(3, 3, "POST /login answered 500 eleven times between 10:12 and 10:40: the session store timed out."),
    ]),
    run(2, "2026-12-01T10:00:00Z", "Two issues, recorded as findings:\n\n- the `queue_items` table has orphan rows;\n- disk on api-1 is 91% full.", [
      finding(1, 2, "Disk on api-1 is 91% full.", 57),
      finding(2, 2, "The `queue_items` table has 14 rows whose project no longer exists."),
    ]),
    run(1, "2026-12-01T09:00:00Z", "09:00: no issues."),
  ],
  2: [
    run(5, "2026-11-28T02:30:00Z", "One slow query, recorded as a finding.", [finding(4, 5, "The nightly export's query on `messages` took 48 s: it has no index on `created`.")]),
    run(4, "2026-11-27T02:30:00Z", "NEEDS ATTENTION: the nightly export did not finish.", [], true),
  ],
};

export function timerAnswers(busy: boolean) {
  let timers = busy ? TIMERS : [];
  let runs = busy ? RUNS : {};
  let next = 3;
  const find = (id: unknown) => timers.find((t) => t.id === id) ?? Promise.reject(`There is no timer ${id}.`);
  const unread = (t: Timer) => (runs[t.id] ?? []).filter(isUnread).length;
  const mapRuns = (f: (r: TimerRun) => TimerRun) => (runs = Object.fromEntries(Object.entries(runs).map(([id, rs]) => [id, rs.map(f)])));
  const change = (id: unknown, over: Partial<Timer>) => {
    timers = timers.map((t) => (t.id === id ? { ...t, ...over } : t));
    return find(id);
  };
  return {
    list_timers: () => timers.map((t) => ({ ...t, unread: unread(t) })),
    add_timer: (a: Args) => {
      const t = timer({ id: next++, project: a.project as string, cron: a.cron as string, prompt: a.prompt as string, created: new Date().toISOString(), last_fired: null });
      timers = [...timers, t];
      return t;
    },
    update_timer: (a: Args) => change(a.id, { cron: a.cron as string, prompt: a.prompt as string }),
    pause_timer: (a: Args) => change(a.id, { paused: !!a.paused, next_fire: a.paused ? null : "2026-12-01T12:00:00Z" }),
    delete_timer: (a: Args) => void (timers = timers.filter((t) => t.id !== a.id)),
    timer_runs: (a: Args) => runs[a.id as number] ?? [],
    ticket_timer_finding: (a: Args) => void mapRuns((r) => ({ ...r, findings: r.findings.map((f) => (f.id === a.id ? { ...f, ticket: 90 } : f)) })),
    see_timer_run: (a: Args) => void mapRuns((r) => (r.id === a.id ? { ...r, seen: true } : r)),
  };
}
