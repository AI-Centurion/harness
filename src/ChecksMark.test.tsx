// The mark in front of a pull request that shows its checks: the exact markup for each state of the checks, a merge
// conflict, a blocked merge and the empty slot kept when other rows have a mark.
import { render } from "@testing-library/react";
import { expect, test } from "vitest";
import { ChecksMark } from "./diff";

type Props = Parameters<typeof ChecksMark>[0];
const markup = (props: Props) => render(<ChecksMark {...props} />).container.innerHTML;
const failed = { state: "failed", failing: ["lint", "test"] } as Props["checks"];
const passed = { state: "passed", failing: [] } as Props["checks"];
const pending = { state: "pending", failing: [] } as Props["checks"];
const none = { state: "none", failing: [] } as Props["checks"];

test("a conflict with failing checks names the conflict and the failing checks", () => {
  expect(markup({ checks: failed, conflict: true, gap: false })).toMatchInlineSnapshot(`"<svg class="mark failed" viewBox="0 0 12 12" role="img" aria-label="Has conflicts" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Has conflicts. Checks failed: lint, test</title><path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0"></path></svg>"`);
});

test("a conflict with passing checks names only the conflict, whatever the lock", () => {
  expect(markup({ checks: passed, conflict: true, gap: false, mergeBlock: "rule" })).toMatchInlineSnapshot(`"<svg class="mark failed" viewBox="0 0 12 12" role="img" aria-label="Has conflicts" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Has conflicts</title><path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0"></path></svg>"`);
});

test("a conflict outranks checks still running", () => {
  expect(markup({ checks: pending, conflict: true, gap: true })).toMatchInlineSnapshot(`"<svg class="mark failed" viewBox="0 0 12 12" role="img" aria-label="Has conflicts" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Has conflicts</title><path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0"></path></svg>"`);
});

test.each([pending, none])("checks %o keep an empty slot only when asked for a gap", (checks) => {
  expect(markup({ checks, conflict: false, gap: true })).toBe('<span class="mark"></span>');
  expect(markup({ checks, conflict: false, gap: false })).toBe("");
});

test("passing checks show a tick", () => {
  expect(markup({ checks: passed, conflict: false, gap: false })).toMatchInlineSnapshot(`"<svg class="mark passed" viewBox="0 0 12 12" role="img" aria-label="Checks passed" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Checks passed</title><path d="M2 6.5l2.8 2.8L10 3"></path></svg>"`);
});

test("passing checks on a blocked merge show a padlock", () => {
  expect(markup({ checks: passed, conflict: false, gap: false, mergeBlock: "rule" })).toMatchInlineSnapshot(`"<svg class="mark passed" viewBox="0 0 12 12" role="img" aria-label="Checks passed. Merge blocked by a required review or branch rule" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Checks passed. Merge blocked by a required review or branch rule</title><path d="M1.5 5.5h9v5.5h-9zM3.5 5.5V3.5a2.5 2.5 0 0 1 5 0v2M4 8.3l1.4 1.4L8 7"></path></svg>"`);
});

test.each([
  ["workflow_scope", "Checks passed. The GitHub login may lack permission to merge workflow changes; run gh auth refresh -h github.com -s workflow"],
  ["unknown", "Checks passed. GitHub reports the merge as blocked"],
] as const)("a padlock for the reason %s says %s", (mergeBlock, label) => {
  const mark = render(<ChecksMark checks={passed} conflict={false} gap={false} mergeBlock={mergeBlock} />).getByRole("img");
  expect([mark.getAttribute("aria-label"), mark.querySelector("title")?.textContent]).toEqual([label, label]);
});

test("failing checks show a warning naming them, blocked or not", () => {
  const open = markup({ checks: failed, conflict: false, gap: true });
  expect(open).toMatchInlineSnapshot(`"<svg class="mark failed" viewBox="0 0 12 12" role="img" aria-label="Checks failed" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"><title>Checks failed: lint, test</title><path d="M6 1.5L11 10.5H1zM6 5v2.3M6 9h0"></path></svg>"`);
  expect(markup({ checks: failed, conflict: false, gap: false, mergeBlock: "rule" })).toBe(open);
});
