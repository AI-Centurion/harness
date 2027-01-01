// The mock's pull request page reads: at once and with nothing saved by default; with `savedView`, a saved view, a late
// quick status and a later full view.
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { pullRequestPageAnswers } from "./pullRequestPage";
import { HARNESS, scenarioFrom } from "./scenarios";

const s = scenarioFrom("?scenario=busy-queue");
const pr = s.prs[HARNESS][0];
const args = { cwd: HARNESS, number: pr.number };
const answers = (search: string) => pullRequestPageAnswers(s, search);

beforeEach(() => vi.useFakeTimers());
afterEach(() => vi.useRealTimers());

// What `promise` resolves to once `ms` have passed, and whether it had resolved a millisecond before.
async function after<T>(promise: Promise<T>, ms: number) {
  let settled = false;
  void promise.then(() => (settled = true));
  await vi.advanceTimersByTimeAsync(ms - 1);
  const early = settled;
  await vi.advanceTimersByTimeAsync(1);
  return { early, value: await promise };
}

test("answers at once with nothing saved, and refuses a pull request the scenario lacks", async () => {
  const plain = answers("");
  expect(plain.saved_pull_request_diff(args)).toBeNull();
  expect((await after(plain.pull_request_diff(args), 1)).early).toBe(true);
  expect(await plain.pull_request_diff(args)).toMatchObject({ number: pr.number, state: "OPEN" });
  expect(await plain.pull_request_status(args)).toEqual({
    number: pr.number, title: pr.title, body: "", headRefName: pr.headRefName, headRefOid: pr.headRefOid ?? "0000000", baseRefName: pr.baseRefName ?? "main",
    url: pr.url, state: "OPEN", isDraft: false, mergeable: "MERGEABLE", mergeStateStatus: "CLEAN", autoMergeRequest: null, checks: pr.checks,
  });
  expect(() => plain.saved_pull_request_diff({ cwd: HARNESS, number: 999 })).not.toThrow();
  await expect(plain.pull_request_diff({ cwd: HARNESS, number: 999 })).rejects.toBe(`no pull request #999 in ${HARNESS}`);
  await expect(plain.pull_request_status({ cwd: "/none", number: pr.number })).rejects.toBe(`no pull request #${pr.number} in /none`);
});

test("with a saved view, the quick status takes 1.5 seconds and the full view 5", async () => {
  const same = answers("?savedView=same-head");
  expect(await after(same.pull_request_status(args), 1500)).toMatchObject({ early: false, value: { state: "OPEN" } });
  expect(await after(same.pull_request_diff(args), 5000)).toMatchObject({ early: false, value: { state: "OPEN" } });
  expect(same.saved_pull_request_diff(args)).toMatchObject({ headRefOid: pr.headRefOid ?? "0000000", state: "OPEN" });
});

test("other-head saves an older head with fewer files, and merged saves an open view of a merged one", async () => {
  const full = await answers("").pull_request_diff(args);
  expect(answers("?savedView=other-head").saved_pull_request_diff(args)).toMatchObject({ headRefOid: "1111111", files: full.files.slice(0, 1) });
  const merged = answers("?savedView=merged");
  expect(merged.saved_pull_request_diff(args)).toMatchObject({ state: "OPEN", files: full.files });
  expect((await after(merged.pull_request_status(args), 1500)).value.state).toBe("MERGED");
});
