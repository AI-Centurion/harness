// The System answers: the runs list, and a feature request joining the queue as a System conversation.
import { expect, test } from "vitest";
import type { QueueItem } from "../util";
import { SYSTEM_RUNS, systemAnswers } from "./system";

test("lists the runs and starts a feature request in the System project", () => {
  let items: QueueItem[] = [];
  const a = systemAnswers(() => items, (i) => (items = i));
  expect(a.list_system_runs()).toBe(SYSTEM_RUNS);
  const item = a.start_feature_request();
  expect(item).toMatchObject({ project_id: "system", state: "talking", role: "feature-request", name: "Feature request" });
  expect(items).toEqual([item]);
  expect(a.start_feature_request().id).toBe(item.id + 1);
});
