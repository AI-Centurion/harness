// The rules update answers: an update only with `?rulesUpdate`, seen once its notice is clicked, gone once restored.
import { expect, test } from "vitest";
import { RULES_AFTER_UPDATE, RULES_BEFORE_UPDATE, rulesUpdateAnswers } from "./rulesUpdate";

test("shows an update with an incoming and a kept rule until its rules are restored", () => {
  let rules = "";
  const a = rulesUpdateAnswers(true, (r) => (rules = r));
  expect(rules).toBe(RULES_AFTER_UPDATE);
  const update = a.rules_last_update();
  expect(update?.incoming_rules.length).toBeGreaterThan(0);
  expect(update?.kept_rules.length).toBeGreaterThan(0);
  expect(update?.seen).toBe(false);
  a.mark_rules_update_seen();
  expect(a.rules_last_update()?.seen).toBe(true);
  expect(a.restore_rules_before_update()).toBe(RULES_BEFORE_UPDATE);
  expect(rules).toBe(RULES_BEFORE_UPDATE);
  expect(a.rules_last_update()).toBeNull();
  expect(() => a.restore_rules_before_update()).toThrow();
});

test("without the flag there is no update and the rules stay", () => {
  let rules = "mine";
  const a = rulesUpdateAnswers(false, (r) => (rules = r));
  expect(a.rules_last_update()).toBeNull();
  expect(rules).toBe("mine");
});
