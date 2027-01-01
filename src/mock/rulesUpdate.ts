// The rules update (rules.rs): with `?rulesUpdate` a new default of the Rules for agents waits for the user's choice,
// so the sidebar shows its notice; opening it starts the conversation about it in Harness, or opens the one started.
import type { Entry } from "../log";
import type { QueueItem } from "../util";
import { makeItem } from "./fixtures";

const SESSION = "sid-rules-update";
const FIRST_MESSAGE = 'The default "Rules for agents" in Harness has changed. The user has rules of their own, so Harness did not replace them.';

export const RULES_UPDATE_LOG: Entry[] = [
  { key: "ru1:0", time: "2026-12-01T11:58:00Z", kind: "task", text: FIRST_MESSAGE },
  { key: "ru2:0", time: "2026-12-01T11:58:20Z", kind: "text", text: "The new default adds one rule: agents merge the base branch before they report. It would remove one of yours: \"Never open a draft pull request.\"\n\nWhat would you like to do?\n1. Use the new default\n2. Keep my rules\n3. Go through the changes" },
];

export function rulesUpdateAnswers(waiting: boolean, items: () => QueueItem[], setItems: (items: QueueItem[]) => void) {
  let talk: QueueItem | null = null;
  return {
    rules_update_pending: () => waiting,
    open_rules_update: () => {
      if (!waiting) throw "No rules update is waiting.";
      if (talk) return talk;
      talk = makeItem({ id: 400, project_id: "harness", state: "talking", category: null, size: null, model: "opus", agent_kind: "terminal", text: FIRST_MESSAGE, name: "New default rules", description: "New default rules", agent_name: "calm-otter", agent_working: false, agent_asking: true, worker_pane: "%40", worker_session_id: SESSION, created_at: "2026-12-01T11:58:00Z", updated_at: "2026-12-01T11:58:20Z" });
      setItems([...items(), talk]);
      return talk;
    },
  };
}

export const RULES_UPDATE_LOGS: Record<string, Entry[]> = { [SESSION]: RULES_UPDATE_LOG };
