import { useRef } from "react";
import { type DiffFile, type PullRequestDiff } from "./types";

// Each fetch brings new objects; keeping the files while the head commit is unchanged keeps DiffBody's memo,
// so a refresh never highlights again.
export function useKeptFiles(pr: PullRequestDiff) {
  const kept = useRef<{ head: string; files: DiffFile[] }>({ head: "", files: [] });
  if (pr.headRefOid !== kept.current.head) kept.current = { head: pr.headRefOid, files: pr.files };
  return kept.current.files;
}
