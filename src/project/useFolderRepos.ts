import { useEffect, useState } from "react";
import { invoke } from "../transport";
import { baseName, type Repo } from "../util";
import { type FolderRepo } from "./types";

// The folders' git answers split into the repositories that loaded and the errors of those that did not, by folder.
export function splitRepos(repos: Record<string, Repo | string>, cwds: string[]) {
  const repoList: FolderRepo[] = cwds.flatMap((cwd) => {
    const answer = repos[cwd];
    return answer && typeof answer === "object" ? [{ cwd, ...answer }] : [];
  });
  const repoErrors: Record<string, string> = Object.fromEntries(
    cwds.flatMap((cwd) => {
      const answer = repos[cwd];
      return typeof answer === "string" ? [[cwd, answer]] : [];
    }),
  );
  return { repoList, repoErrors };
}

// A folder's repository name on GitHub (`harness` for AI-Centurion/harness), or the folder's name when it has none.
export const repoLabel = (folderRepos: Record<string, string>, cwd: string) => folderRepos[cwd]?.split("/").pop() || baseName(cwd);

// owner/name of each context folder's origin remote, for its row in Project context.
export function useFolderRepos(projectContexts?: string[]) {
  const [folderRepos, setFolderRepos] = useState<Record<string, string>>({});
  const foldersKey = projectContexts?.join("\n") ?? "";
  useEffect(() => {
    const list = foldersKey ? foldersKey.split("\n") : [];
    if (!list.length) return;
    let stopped = false;
    invoke<(string | null)[]>("folder_repos", { paths: list })
      .then((r) => !stopped && setFolderRepos(Object.fromEntries(list.flatMap((f, i) => (r[i] ? [[f, r[i]]] : [])))))
      .catch(() => {});
    return () => {
      stopped = true;
    };
  }, [foldersKey]);
  return folderRepos;
}
