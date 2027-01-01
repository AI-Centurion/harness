import { type ReactNode } from "react";
import { type FileSource } from "./files";
import { DiffFiles } from "./DiffFiles";
import { CHECKING, describePrStatus } from "./describePrStatus";
import { type DiffFile, type PullRequestDiff } from "./types";

// What a saved pull request view shows while GitHub has not confirmed it: while `firstLoad`, its state, checks and
// actions are not shown as current; while `headMoved`, nor are its files, reviewers, commits and actions (usePullRequest).
export type OutOfDate = { firstLoad: boolean; headMoved: boolean };

// The facts a saved view shows that may be out of date.
export const listOutOfDateFacts = ({ firstLoad, headMoved }: OutOfDate) => [...(firstLoad ? ["checks"] : []), ...(headMoved ? ["files", "reviewers", "commits"] : [])];

// Where the pull request stands, as describePrStatus says, or Checking while that may be out of date.
export const describeShownStatus = (pr: PullRequestDiff, quality: number | null, { firstLoad }: OutOfDate) => (firstLoad ? CHECKING : describePrStatus(pr, quality));

// `children`, the actions on the pull request, only once nothing shown is out of date.
export const CurrentActions = ({ outOfDate, children }: { outOfDate: OutOfDate; children: ReactNode }) => (outOfDate.firstLoad || outOfDate.headMoved ? null : children);

// The pull request's files, or Loading while those shown are of an older head commit.
export const FilesOrLoading = ({ outOfDate, files, source }: { outOfDate: OutOfDate; files: DiffFile[]; source: FileSource }) =>
  outOfDate.headMoved ? <p className="muted diff-note">Loading…</p> : <DiffFiles files={files} source={source} />;
