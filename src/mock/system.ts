// The hidden System project, where Harness's helper agents run: a Slack thread's Claude and a feature request among
// its conversations, and the one-shot runs list_system_runs lists (system_runs.rs), each with its transcript. The
// sidebar lists System only with Show system project on in Settings.
import type { Entry } from "../log";
import type { SystemRun } from "../project/SystemRunsGroup";
import type { QueueItem } from "../util";
import { makeItem, makeProject } from "./fixtures";

export const SYSTEM = makeProject("system", "System", { hidden: true, project_contexts: [] });

const talking = (over: Partial<QueueItem>) =>
  makeItem({ project_id: "system", state: "talking", category: null, size: null, model: "opus", agent_kind: "terminal", created_at: "2026-12-01T10:00:00Z", updated_at: "2026-12-01T11:50:00Z", ...over });

export const SYSTEM_ITEMS: QueueItem[] = [
  talking({ id: 300, name: "Slack: launch", description: "Slack: launch", role: "slack", agent_name: "deft-heron", agent_working: false, agent_asking: true, worker_pane: "%11", worker_session_id: "sid-slack-launch" }),
  talking({ id: 301, name: "Feature request", description: "Feature request", role: "feature-request", agent_name: "keen-finch", agent_working: false, agent_asking: true, worker_pane: "%12", worker_session_id: "sid-feature-request" }),
];

const run = (id: number, role: string, title: string, started_at: string, ended_at: string | null, error: string | null = null): SystemRun => ({ id, role, title, session_id: `sid-run-${id}`, started_at, ended_at, error });

export const SYSTEM_RUNS: SystemRun[] = [
  run(6, "triager", "T121 in Harness", "2026-12-01T11:58:00Z", null),
  run(5, "judge", "#42 in harness", "2026-12-01T11:40:00Z", "2026-12-01T11:41:10Z"),
  run(4, "slack-triager", "Slack: billing", "2026-12-01T11:20:00Z", "2026-12-01T11:20:40Z"),
  run(3, "context-mapper", "Map billing-api", "2026-12-01T10:05:00Z", "2026-12-01T10:09:00Z"),
  run(2, "judge", "#39 in harness", "2026-12-01T09:30:00Z", "2026-12-01T09:30:05Z", "Harness quit during the run."),
];

export const SYSTEM_LOGS: Record<string, Entry[]> = {
  "sid-feature-request": [
    { key: "fr1:0", time: "2026-12-01T11:45:00Z", kind: "task", text: "I want to ask for a feature in Harness." },
    { key: "fr2:0", time: "2026-12-01T11:45:10Z", kind: "text", text: "What should the feature do: what would you see or do, and when?" },
    { key: "fr3:0", time: "2026-12-01T11:47:00Z", kind: "message", text: "Let me pin a project to the top of the sidebar." },
    { key: "fr4:0", time: "2026-12-01T11:47:20Z", kind: "text", text: "Here is the draft:\n\n**Pin a project to the top of the sidebar**\n\nA pinned project stays first in the sidebar, above the drag order, so the one I work in most is always in the same place.\n\nShall I file it?" },
  ],
  "sid-run-5": [
    { key: "j1:0", time: "2026-12-01T11:40:00Z", kind: "task", text: "Pull request #42: fix: stop long project names from pushing the sidebar wider" },
    { key: "j2:0", time: "2026-12-01T11:41:00Z", kind: "text", text: '{"merge": true, "reason": "A CSS-only change with a screenshot check that would fail if it were wrong."}' },
  ],
};

let next = 302;

// The System answers: its runs, and the feature-request conversation the version line's plus button starts.
export function systemAnswers(items: () => QueueItem[], setItems: (items: QueueItem[]) => void) {
  return {
    list_system_runs: () => SYSTEM_RUNS,
    start_feature_request: () => {
      const id = next++;
      const item = talking({ id, text: "I want to ask for a feature in Harness.", worker_pane: `%${id}`, worker_session_id: `sid-feature-request-${id}`, name: "Feature request", description: "Feature request", role: "feature-request", agent_name: "new-finch", agent_working: true, created_at: new Date().toISOString(), updated_at: new Date().toISOString() });
      setItems([...items(), item]);
      return item;
    },
  };
}
