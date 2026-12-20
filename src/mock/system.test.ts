// The System answers: the runs list, and an issue report joining the queue as a System conversation.
import { expect, test } from "vitest";
import type { QueueItem } from "../util";
import { SYSTEM_RUNS, systemAnswers } from "./system";

test("lists the runs and starts an issue report in the System project", () => {
  let items: QueueItem[] = [];
  const a = systemAnswers(() => items, (i) => (items = i));
  expect(a.list_system_runs()).toBe(SYSTEM_RUNS);
  const item = a.start_issue_report();
  expect(item).toMatchObject({ project_id: "system", state: "talking", role: "issue-report", name: "Feature or bug" });
  expect(items).toEqual([item]);
  expect(a.start_issue_report().id).toBe(item.id + 1);
});
