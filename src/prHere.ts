import type { Project, PullRequest, QueueItem } from "./util";

// Whether project `projectId` lists and counts pull request `pr` of the repository at folder `cwd`.
export type PrHere = (projectId: string, cwd: string, pr: PullRequest) => boolean;

// What tells a pull request's items: its number, branch and URL.
type PrKey = Pick<PullRequest, "number" | "headRefName" | "url">;

// The GitHub repository (`owner/name`, lowercased) of the folder at a path, when known.
export type RepoOf = (folder: string) => string | undefined;

// `owner/name`, lowercased, of a GitHub pull request URL; undefined for anything else.
const urlRepo = (url: string | null | undefined) => url?.match(/github\.com\/([^/]+\/[^/]+)\/pull\//)?.[1].toLowerCase();

// Pull request `pr`, of GitHub repository `repo` when known, as seen from a folder; `here` tells whether another folder
// is the same place: that folder, or a clone of the same repository. A folder whose repository is not known is only itself.
type PrPlace = { pr: PrKey; repo: string | undefined; here: (folder: string | null | undefined) => boolean };

function placeOf(cwd: string, pr: PrKey, repoOf: RepoOf): PrPlace {
  const repo = repoOf(cwd) ?? urlRepo(pr.url);
  return { pr, repo, here: (folder) => !!folder && (folder === cwd || (!!repo && repoOf(folder) === repo)) };
}

// Whether queue item or conversation `item`, of a project with folders `folders`, is on the pull request at `place`:
// the pull request it recorded, or its branch, now or earlier, in one of its project's folders there.
function isOnPr(item: QueueItem, folders: string[], { pr, repo, here }: PrPlace) {
  const recorded = item.pr_number === pr.number && (here(item.pr_folder) || (!!repo && urlRepo(item.pr_url) === repo));
  const onBranch = item.branch === pr.headRefName || item.earlier_branches.includes(pr.headRefName);
  return recorded || (!!pr.headRefName && onBranch && folders.some(here));
}

// The queue items and conversations of `items` that are on pull request `pr` of the repository at folder `cwd`.
export type PrOwners = (cwd: string, pr: PrKey) => QueueItem[];

export function makePrOwners(projects: Project[], items: QueueItem[], repoOf: RepoOf = () => undefined): PrOwners {
  const folders = new Map(projects.map((p) => [p.id, p.project_contexts.map((f) => f.path)]));
  return (cwd, pr) => {
    const place = placeOf(cwd, pr, repoOf);
    return items.filter((i) => isOnPr(i, folders.get(i.project_id) ?? [], place));
  };
}

// A pull request of a repository several projects hold (in one folder or in clones of it) shows only in the projects
// with a queue item or conversation on it; when no project has one, it shows in all of them. A conversation's branch is
// recorded only when it is not the default branch (conversation_branch.rs), so it never claims every pull request.
export function makePrHere(projects: Project[], items: QueueItem[], repoOf: RepoOf = () => undefined): PrHere {
  const ownersOf = makePrOwners(projects, items, repoOf);
  return (projectId, cwd, pr) => {
    const owners = ownersOf(cwd, pr);
    return !owners.length || owners.some((i) => i.project_id === projectId);
  };
}
