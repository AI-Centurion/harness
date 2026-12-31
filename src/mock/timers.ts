// The timer commands: in busy-queue the harness project has an hourly log check with a flagged run and a findings-only
// run, both unread, and a quiet one; a paused nightly check with an unread findings-only run and a flagged run already
// seen; and three timers on GitHub: one whose change waits for its pull request, one with open findings, and one in a
// repository whose timers GitHub switched off. The other scenarios have none. Adding, changing, pausing and deleting change the list; Create ticket marks the
// finding; clicking an unread run marks it seen.
import type { GitHubTimerResults, GitHubTimerRun } from "../timers/githubResults";
import type { GitHubTimerOptions } from "../timers/TimerLocation";
import { type GitHubTimerState, isUnread, type Timer, type TimerFinding, type TimerRun, type TimerSettings } from "../timers/timers";

type Args = Record<string, unknown>;

// The GitHub side of a timer that runs on the Mac.
export const ON_THIS_MAC: GitHubTimerState & Pick<TimerSettings, "repository" | "secrets"> = {
  repository: null,
  secrets: [],
  timezone: null,
  leaving_repository: null,
  removed: false,
  unpublished_changes: 0,
  pull_request: null,
  publish_error: null,
};

const timer = (over: Partial<Timer> & Pick<Timer, "id" | "cron" | "prompt">): Timer => ({
  project: "harness",
  paused: false,
  created: "2026-11-20T09:00:00Z",
  last_fired: "2026-12-01T11:00:00Z",
  next_fire: "2026-12-01T12:00:00Z",
  unread: 0,
  ...ON_THIS_MAC,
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
  timer({
    id: 3,
    cron: "15 7 * * 1-5",
    prompt: "Check that last night's backup can be read back",
    last_fired: null,
    next_fire: "2026-12-02T07:15:00Z",
    repository: "me/harness",
    secrets: ["BACKUP_READ_KEY"],
    timezone: "Europe/Amsterdam",
    pull_request: "https://github.com/me/harness/pull/48",
  }),
  timer({ id: 4, cron: "0 * * * *", prompt: "Read the API's logs for new errors", last_fired: null, repository: "me/harness", secrets: ["LOGS_TOKEN"], timezone: "Europe/Amsterdam" }),
  timer({ id: 5, cron: "0 9 * * 1", prompt: "Check the site for broken links", last_fired: null, next_fire: "2026-12-07T09:00:00Z", repository: "me/harness-site", timezone: "Europe/Amsterdam" }),
];

const githubRun = (number: number, started: string, conclusion: string | null = "success"): GitHubTimerRun => ({ url: `https://github.com/me/harness/actions/runs/${number}`, started, conclusion });
const RESULTS: GitHubTimerResults[] = [
  { timer: 3, runs_this_week: 0, runs: [], findings: [], workflow_state: "active", error: null },
  {
    timer: 4,
    runs_this_week: 24,
    runs: [githubRun(903, "2026-12-01T11:04:00Z", null), githubRun(902, "2026-12-01T10:06:00Z"), githubRun(901, "2026-12-01T09:03:00Z", "failure"), githubRun(900, "2026-12-01T08:05:00Z")],
    findings: [{ number: 63, title: "POST /login answers 500 when the session store times out", url: "https://github.com/me/harness/issues/63", updated: "2026-12-01T10:08:00Z" }],
    workflow_state: "active",
    error: null,
  },
  { timer: 5, runs_this_week: 0, runs: [githubRun(700, "2026-09-28T09:05:00Z")], findings: [], workflow_state: "disabled_inactivity", error: null },
];

const GITHUB_TIMER_OPTIONS: GitHubTimerOptions = { repositories: ["me/harness", "me/harness-site"], timezone: "Europe/Amsterdam" };
const SECRET_NAMES: Record<string, string[]> = { "me/harness": ["BACKUP_READ_KEY", "LOGS_TOKEN"] };

// What a change to a timer leaves behind when GitHub runs it: a pull request to merge.
const published = (t: Timer): Timer => (t.repository ? { ...t, timezone: "Europe/Amsterdam", pull_request: "https://github.com/me/harness/pull/49" } : t);
const settingsOf = (a: Args) => ({ cron: a.cron, prompt: a.prompt, repository: a.repository || null, secrets: a.secrets || [] }) as TimerSettings;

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
  let next = 6;
  const find = (id: unknown) => timers.find((t) => t.id === id) ?? Promise.reject(`There is no timer ${id}.`);
  const unread = (t: Timer) => (runs[t.id] ?? []).filter(isUnread).length;
  const mapRuns = (f: (r: TimerRun) => TimerRun) => (runs = Object.fromEntries(Object.entries(runs).map(([id, rs]) => [id, rs.map(f)])));
  const change = (id: unknown, over: Partial<Timer>) => {
    timers = timers.map((t) => (t.id === id ? published({ ...t, ...over }) : t));
    return find(id);
  };
  return {
    list_timers: () => timers.map((t) => ({ ...t, unread: unread(t) })),
    add_timer: (a: Args) => {
      const t = published(timer({ id: next++, project: a.project as string, ...settingsOf(a), created: new Date().toISOString(), last_fired: null }));
      timers = [...timers, t];
      return t;
    },
    update_timer: (a: Args) => change(a.id, settingsOf(a)),
    pause_timer: (a: Args) => change(a.id, { paused: !!a.paused, next_fire: a.paused ? null : "2026-12-01T12:00:00Z" }),
    delete_timer: (a: Args) => {
      if (timers.some((t) => t.id === a.id && t.repository)) return change(a.id, { removed: true });
      timers = timers.filter((t) => t.id !== a.id);
      return null;
    },
    github_timer_results: () => RESULTS,
    github_timer_options: () => GITHUB_TIMER_OPTIONS,
    timer_secret_names: (a: Args) => SECRET_NAMES[a.repository as string] || [],
    timer_runs: (a: Args) => runs[a.id as number] ?? [],
    ticket_timer_finding: (a: Args) => void mapRuns((r) => ({ ...r, findings: r.findings.map((f) => (f.id === a.id ? { ...f, ticket: 90 } : f)) })),
    see_timer_run: (a: Args) => void mapRuns((r) => (r.id === a.id ? { ...r, seen: true } : r)),
  };
}
