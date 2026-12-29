import { type ReactNode } from "react";
import { workOn } from "../util";
import { type DiffFile, type PullRequestDiff, type Tokens } from "./types";
import { CommitList } from "./CommitList";
import { who } from "./who";
import { Counts } from "./Counts";
import { hasTokens, TokensFact } from "./TokensFact";
import { ReviewersFact } from "./ReviewersFact";
import { BusyWorkers } from "./BusyWorkers";
import { CheckRuns, showsChecks } from "./CheckRuns";

// What the facts are drawn from.
export type FactContext = {
  pr: PullRequestDiff;
  files: DiffFile[];
  tokens: Tokens | string | null;
  closed: boolean;
  busy: ReturnType<typeof workOn>;
  onOpenPr: (number: number) => void;
  onWorker: (id: number) => void;
};

// Where a pinned fact sits on the page: in the wrapping line of short ones, as a panel below it, or last, with what is
// happening on the branch.
export type FactPlace = "line" | "panel" | "activity";

// One fact about the pull request: what it is called under Info, and its markup, null when it has nothing to show.
type Fact = { id: string; label: string; place: FactPlace; show: (c: FactContext) => ReactNode };

// The pull request's owner/name on GitHub, from its link.
const repoOf = (pr: PullRequestDiff) => pr.url.match(/^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\//)?.[1];

const RepositoryFact = ({ repo }: { repo: string }) => (
  <span>
    <span className="muted">Repository</span> {repo}
  </span>
);

const BranchesFact = ({ pr }: { pr: PullRequestDiff }) => {
  const org = repoOf(pr)?.split("/")[0];
  return (
    <span>
      <span className="muted">Branch</span> <code className="pr-branch">{org ? `${org}/${pr.baseRefName}` : pr.baseRefName}</code> <span aria-label="from">←</span> <code className="pr-branch">{pr.headRefName}</code>
    </span>
  );
};

const FilesFact = ({ files }: { files: DiffFile[] }) => (
  <span>
    {files.length} {files.length === 1 ? "file" : "files"} changed <Counts f={{ add: files.reduce((n, f) => n + f.add, 0), del: files.reduce((n, f) => n + f.del, 0) }} />
  </span>
);

const OpenedFact = ({ pr }: { pr: PullRequestDiff }) => (
  <span>
    <span className="muted">Opened</span> <time dateTime={pr.createdAt}>{new Date(pr.createdAt).toLocaleDateString(undefined, { dateStyle: "medium" })}</time>
    {pr.author && <span className="muted"> by</span>}
    {pr.author && ` ${who(pr.author)}`}
  </span>
);

// In the order Info lists them.
export const FACTS: Fact[] = [
  { id: "repository", label: "Repository", place: "line", show: (c) => {
      const repo = repoOf(c.pr);
      return repo ? <RepositoryFact repo={repo} /> : null;
    } },
  { id: "branches", label: "Branches", place: "line", show: (c) => <BranchesFact pr={c.pr} /> },
  { id: "files", label: "Files changed", place: "line", show: (c) => <FilesFact files={c.files} /> },
  { id: "opened", label: "Opened", place: "line", show: (c) => <OpenedFact pr={c.pr} /> },
  { id: "tokens", label: "Tokens", place: "line", show: (c) => (hasTokens(c.tokens) ? <TokensFact tokens={c.tokens} /> : null) },
  { id: "reviewers", label: "Reviewers", place: "line", show: (c) => (c.pr.reviewers ? <ReviewersFact reviewers={c.pr.reviewers} /> : null) },
  { id: "agents", label: "Agents", place: "activity", show: (c) => (!c.closed && c.busy.length > 0 ? <BusyWorkers busy={c.busy} onWorker={c.onWorker} /> : null) },
  { id: "checks", label: "Checks", place: "panel", show: (c) => (showsChecks(c.pr.checks) ? <CheckRuns checks={c.pr.checks} /> : null) },
  { id: "commits", label: "Commits", place: "activity", show: (c) => (c.pr.commits && c.pr.commits.length > 0 ? <CommitList commits={c.pr.commits} onOpenPr={c.onOpenPr} /> : null) },
];
