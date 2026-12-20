// The timer commands: in busy-queue the harness project has an hourly log check with three findings over two runs,
// and a paused nightly one; the other scenarios have none. Adding, changing, pausing and deleting change the list.
import type { Timer, TimerFinding } from "../timers/timers";

type Args = Record<string, unknown>;

const timer = (over: Partial<Timer> & Pick<Timer, "id" | "cron" | "prompt">): Timer => ({
  project: "harness",
  paused: false,
  created: "2026-11-20T09:00:00Z",
  last_fired: "2026-12-01T11:00:00Z",
  next_fire: "2026-12-01T12:00:00Z",
  ...over,
});

export const TIMERS: Timer[] = [
  timer({ id: 1, cron: "0 * * * *", prompt: "Check the production logs and the database for errors\n\nLook at the last hour of the API's logs and the database's error table. Report each new error." }),
  timer({ id: 2, cron: "30 2 * * 1-5", prompt: "Look for slow queries from the night's batch jobs", paused: true, last_fired: "2026-11-28T02:30:00Z", next_fire: null }),
];

const finding = (id: number, run: number, run_started: string, text: string): TimerFinding => ({ id, run, text, created: run_started, run_started, queue_item: null });

export const FINDINGS: Record<number, TimerFinding[]> = {
  1: [
    finding(3, 2, "2026-12-01T11:00:00Z", "POST /login answered 500 eleven times between 10:12 and 10:40: the session store timed out."),
    finding(2, 1, "2026-12-01T10:00:00Z", "The `queue_items` table has 14 rows whose project no longer exists."),
    finding(1, 1, "2026-12-01T10:00:00Z", "Disk on api-1 is 91% full."),
  ],
};

export function timerAnswers(busy: boolean) {
  let timers = busy ? TIMERS : [];
  let next = 3;
  const find = (id: unknown) => timers.find((t) => t.id === id) ?? Promise.reject(`There is no timer ${id}.`);
  const change = (id: unknown, over: Partial<Timer>) => {
    timers = timers.map((t) => (t.id === id ? { ...t, ...over } : t));
    return find(id);
  };
  return {
    list_timers: () => timers,
    add_timer: (a: Args) => {
      const t = timer({ id: next++, project: a.project as string, cron: a.cron as string, prompt: a.prompt as string, created: new Date().toISOString(), last_fired: null });
      timers = [...timers, t];
      return t;
    },
    update_timer: (a: Args) => change(a.id, { cron: a.cron as string, prompt: a.prompt as string }),
    pause_timer: (a: Args) => change(a.id, { paused: !!a.paused, next_fire: a.paused ? null : "2026-12-01T12:00:00Z" }),
    delete_timer: (a: Args) => void (timers = timers.filter((t) => t.id !== a.id)),
    timer_findings: (a: Args) => FINDINGS[a.id as number] ?? [],
  };
}
