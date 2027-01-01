import { type MergeBlock, type PullRequest } from "../util";
import { type Person } from "./who";
import { type RunResult } from "./RunMark";

// One pull request with its diff parsed into files, as `pull_request_diff` returns it.
export type PullRequestDiff = {
  number: number;
  title: string;
  headRefName: string;
  headRefOid: string;
  baseRefName: string;
  url: string;
  state: string;
  isDraft: boolean;
  mergeable: string;
  mergeStateStatus: string;
  // Why a BLOCKED one cannot merge; null for any other state, missing from views saved by an older version.
  mergeBlock?: MergeBlock | null;
  // Non-null once auto-merge is on: GitHub merges the pull request when its requirements are met.
  autoMergeRequest: object | null;
  // Whether the repository allows auto-merge.
  autoMergeAllowed: boolean;
  reviewRequested: boolean;
  mine: boolean;
  createdAt: string;
  author: Person | null;
  // Null when GitHub could not be asked; `state` is null for someone asked who has not reviewed yet.
  reviewers: (Person & { state: string | null })[] | null;
  // `runs`: each check run and commit status, with the step a running GitHub Actions job is on (else its name).
  // `result` tells skipped and cancelled checks apart for their mark; missing from lists stored by an older version.
  checks: PullRequest["checks"] & { runs?: { name: string; state: "running" | "passed" | "failed"; result?: RunResult; step: string; startedAt?: string | null; completedAt?: string | null }[] };
  body: string;
  // As in `PullRequest`.
  lacksScreenshots?: boolean;
  files: DiffFile[];
  // Missing from views saved by an older version; null when GitHub could not be asked.
  commits?: Commit[] | null;
};

// What one quick `gh pr view` call gives of a pull request, as `pull_request_status` returns it.
export type PullRequestStatus = Pick<
  PullRequestDiff,
  "number" | "title" | "body" | "headRefName" | "headRefOid" | "baseRefName" | "url" | "state" | "isDraft" | "mergeable" | "mergeStateStatus" | "autoMergeRequest" | "checks"
>;

// A commit's first message line and commit date. `fromBase` names the base branch when the commit merges it in; for
// another merge commit, `pr` is the pull request into this one's branch behind the branch merged in, if any.
export type Commit = { oid: string; message: string; date: string; fromBase?: string | null; pr: { number: number; title: string; url: string } | null };

// A diff's lines and files, as src-tauri/src/git.rs `parse_diff` makes them.
export type DiffLine = { kind: "hunk" | "add" | "del" | "ctx"; text: string; old?: number; new?: number };
export type DiffFile = {
  path: string;
  from: string;
  status: "" | "added" | "deleted" | "renamed";
  binary: boolean;
  add: number;
  del: number;
  lines: DiffLine[];
  // Lines past the caps, counted but not drawn.
  left: number;
};

export type MergeState = "idle" | "confirm" | "updating" | "waiting" | "merging" | "merged" | "cancelling";
export type Run = NonNullable<PullRequestDiff["checks"]["runs"]>[number];
export type Tokens = [number, number, number, number];
// To the worker kept for this pull request while its checks run (`holder`), else a new item at the front of the queue.
export type SendRequest = (instruction: string, kind?: string) => Promise<string>;
