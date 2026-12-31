// The pull request page's reads (commands/prs.rs): the full view, the quick status and the saved view. With `&savedView=`
// in the address of /mock.html, a saved view shows first, the quick status takes STATUS_MS and the full view FULL_VIEW_MS: `same-head` saved at the
// current head commit, `other-head` saved at an older one, with fewer files, and `merged` saved while open, merged since.
import { makePrDiff } from "./fixtures";
import { type Scenario } from "./scenarios";
import type { PullRequestDiff, PullRequestStatus } from "../diff/types";

const STATUS_MS = 1500;
const FULL_VIEW_MS = 5000;

const wait = (ms: number) => new Promise((done) => setTimeout(done, ms));
const OLDER_HEAD = "1111111";

type Args = Record<string, unknown>;

export function pullRequestPageAnswers(s: Scenario, search = location.search) {
  const savedView = new URLSearchParams(search).get("savedView");
  // The scenario's pull request `number` in folder `cwd` as GitHub has it now; GitHub's error when there is none.
  const current = (a: Args) => {
    const pr = s.prs[a.cwd as string]?.find((p) => p.number === a.number);
    if (!pr) throw `no pull request #${a.number} in ${a.cwd}`;
    return makePrDiff(pr, savedView === "merged" ? { state: "MERGED" } : {});
  };
  return {
    pull_request_diff: async (a: Args) => {
      const pr = current(a);
      if (savedView) await wait(FULL_VIEW_MS);
      return pr;
    },
    pull_request_status: async (a: Args) => {
      const pr = current(a);
      if (savedView) await wait(STATUS_MS);
      return statusOf(pr);
    },
    saved_pull_request_diff: (a: Args) => {
      if (!savedView) return null;
      const pr = current(a);
      if (savedView === "other-head") return { ...pr, headRefOid: OLDER_HEAD, files: pr.files.slice(0, 1) };
      return { ...pr, state: "OPEN" };
    },
  };
}

// The fields of `pr` that `pull_request_status` gives.
function statusOf(pr: PullRequestDiff): PullRequestStatus {
  const { number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, mergeStateStatus, autoMergeRequest, checks } = pr;
  return { number, title, body, headRefName, headRefOid, baseRefName, url, state, isDraft, mergeable, mergeStateStatus, autoMergeRequest, checks };
}
