import type { Project, PullRequest, QueueItem } from "./util";

// Whether project `projectId` lists and counts pull request `pr` of the repository at folder `cwd`.
export type PrHere = (projectId: string, cwd: string, pr: PullRequest) => boolean;

// The GitHub repository (`owner/name`, lowercased) of the folder at a path, when known.
export type RepoOf = (folder: string) => string | undefined;

// `owner/name`, lowercased, of a GitHub pull request URL; undefined for anything else.
const urlRepo = (url: string | null | undefined) => url?.match(/github\.com\/([^/]+\/[^/]+)\/pull\//)?.[1].toLowerCase();

// Whether queue item or conversation `item`, of a project with folders `folders`, is on pull request `pr` of repository
// `repo` at folder `cwd`: the pull request it recorded, or its branch in a clone of that repository among its project's
// folders. Clones of one repository count as one place; a folder whose repository is not known only as itself.
function isOnPr(item: QueueItem, folders: string[], cwd: string, repo: string | undefined, pr: PullRequest, repoOf: RepoOf) {
  const here = (folder: string | null | undefined) => !!folder && (folder === cwd || (!!repo && repoOf(folder) === repo));
  const recorded = item.pr_number === pr.number && (here(item.pr_folder) || (!!repo && urlRepo(item.pr_url) === repo));
  return recorded || (item.branch === pr.headRefName && folders.some(here));
}

// A pull request of a repository several projects hold (in one folder or in clones of it) shows only in the projects
// with a queue item or conversation on it; when no project has one, it shows in all of them. A conversation's branch is
// recorded only when it is not the default branch (conversation_branch.rs), so it never claims every pull request.
export function makePrHere(projects: Project[], items: QueueItem[], repoOf: RepoOf = () => undefined): PrHere {
  const folders = new Map(projects.map((p) => [p.id, p.project_contexts.map((f) => f.path)]));
  return (projectId, cwd, pr) => {
    const repo = repoOf(cwd) ?? urlRepo(pr.url);
    const owners = items.filter((i) => isOnPr(i, folders.get(i.project_id) ?? [], cwd, repo, pr, repoOf));
    return !owners.length || owners.some((i) => i.project_id === projectId);
  };
}
