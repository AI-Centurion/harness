// The rules update answers: waiting only with `?rulesUpdate`, and one conversation however often it is opened.
import { expect, test } from "vitest";
import type { QueueItem } from "../util";
import { rulesUpdateAnswers } from "./rulesUpdate";

test("opens one conversation in Harness while the update waits", () => {
  let items: QueueItem[] = [];
  const a = rulesUpdateAnswers(true, () => items, (i) => (items = i));
  expect(a.rules_update_pending()).toBe(true);
  const item = a.open_rules_update();
  // It waits for the user's answer to its first question.
  expect(item).toMatchObject({ project_id: "harness", state: "talking", agent_working: false, agent_asking: true });
  expect(a.open_rules_update()).toBe(item);
  expect(items).toEqual([item]);
});

test("without the flag nothing waits", () => {
  const a = rulesUpdateAnswers(false, () => [], () => {});
  expect(a.rules_update_pending()).toBe(false);
  expect(() => a.open_rules_update()).toThrow();
});
