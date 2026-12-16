import type { Project, PullRequest, QueueItem } from "./util";

// Whether project `projectId` lists and counts pull request `pr` of the repository at folder `cwd`.
export type PrHere = (projectId: string, cwd: string, pr: PullRequest) => boolean;

// Whether queue item `item`, of a project with folders `folders`, is on pull request `pr` at folder `cwd`: its
// recorded pull request, or its branch in one of its project's folders.
function isOnPr(item: QueueItem, folders: string[], cwd: string, pr: PullRequest) {
  return (item.pr_folder === cwd && item.pr_number === pr.number) || (item.branch === pr.headRefName && folders.includes(cwd));
}

// A pull request in a folder several projects share shows only in the projects with a queue item on it (a conversation
// does not count); when no project has one, it shows in all of them.
export function makePrHere(projects: Project[], items: QueueItem[]): PrHere {
  const folders = new Map(projects.map((p) => [p.id, p.project_contexts.map((f) => f.path)]));
  const tickets = items.filter((i) => i.state !== "talking");
  return (projectId, cwd, pr) => {
    const owners = tickets.filter((i) => isOnPr(i, folders.get(i.project_id) ?? [], cwd, pr));
    return !owners.length || owners.some((i) => i.project_id === projectId);
  };
}
