// The new-project scenario: busy-queue with one more project, Recipe app, that has no context yet and is selected,
// and what the new project page asks for: the person's GitHub accounts and their repositories, and the places folders
// are added from. Every repository and folder the page offers comes with two open pull requests, so the sidebar's
// groups fill once the first one is added.
import type { GithubOwner, OwnerRepo } from "../newProject/types";
import type { Project, PullRequest } from "../util";
import { makePr, makeProject } from "./fixtures";

export const NEW_PROJECT_ID = "recipes";
// The mock's folders location (ipc.ts), where it clones repositories too.
const WORKSPACE = "/Users/me/workspace";
const DESKTOP = "/Users/me/Desktop";
// The fixtures' fixed time (scenarios.ts NOW), not imported, as scenarios.ts imports this file.
const NOW = Date.parse("2026-12-01T12:00:00Z");
const hoursAgo = (h: number) => new Date(NOW - h * 3600_000).toISOString();

export const newProject = (): Project => makeProject(NEW_PROJECT_ID, "Recipe app", { project_contexts: [] });

const OWNERS: GithubOwner[] = [
  { login: "acme", personal: false, recent_pull_requests: 41 },
  { login: "will-codes", personal: true, recent_pull_requests: 6 },
  { login: "acme-labs", personal: false, recent_pull_requests: 2 },
  { login: "oss-collective", personal: false, recent_pull_requests: 0 },
];
const repo = (owner: string, name: string, hours: number, isPrivate = false): OwnerRepo => ({ nameWithOwner: `${owner}/${name}`, updatedAt: hoursAgo(hours), isPrivate });
const REPOS: Record<string, OwnerRepo[]> = {
  acme: [
    repo("acme", "widgets", 2, true),
    repo("acme", "billing-api", 26, true),
    repo("acme", "harness", 72),
    repo("acme", "gadgets", 170, true),
    repo("acme", "design-system", 340),
    repo("acme", "status-page", 900),
    repo("acme", "infra", 2000, true),
  ],
  "will-codes": [repo("will-codes", "notes", 4), repo("will-codes", "dotfiles", 120), repo("will-codes", "recipe-scraper", 500), repo("will-codes", "blog", 800), repo("will-codes", "advent-2026", 1500)],
  "acme-labs": [repo("acme-labs", "prototype-ai", 30, true), repo("acme-labs", "experiments", 400)],
  "oss-collective": [],
};
const FOLDERS: Record<string, string[]> = { [WORKSPACE]: ["harness", "billing-api", "widgets", "notes", "sketches"], [DESKTOP]: ["sketchbook", "scratch"] };

// Two open pull requests for each folder the scenario's project can be given: every folder in a place, and every
// repository cloned into the folders location.
export function newProjectPullRequests(): Record<string, PullRequest[]> {
  const prs = (folder: string) => [
    makePr(1, { title: "Add a shopping list built from the week's recipes", headRefName: "shopping-list", url: `https://github.com/acme/${folder}/pull/1` }),
    makePr(2, { title: "Scale ingredient amounts by servings", headRefName: "scale-servings", url: `https://github.com/acme/${folder}/pull/2`, readyToMerge: false }),
  ];
  const folders = Object.entries(FOLDERS).flatMap(([place, names]) => names.map((n) => `${place}/${n}`));
  const clones = Object.values(REPOS).flatMap((list) => list.map((r) => `${WORKSPACE}/${r.nameWithOwner.split("/")[1]}`));
  return Object.fromEntries([...folders, ...clones].map((path) => [path, prs(path.split("/").pop()!)]));
}

// The new project page's commands. `location` is the folders location set in Settings; the Mac's picker adds DESKTOP.
export function newProjectAnswers(location: () => string) {
  const places = [location()];
  const folders = structuredClone(FOLDERS);
  return {
    github_owners: () => OWNERS,
    owner_repos: (a: Record<string, unknown>) => REPOS[a.owner as string] ?? [],
    create_github_repo: (a: Record<string, unknown>) => {
      const created = repo(a.owner as string, a.name as string, 0, true);
      (REPOS[a.owner as string] ??= []).unshift(created);
      return created.nameWithOwner;
    },
    folder_places: () => places.map((p) => ({ location: p, folders: (folders[p] ?? []).map((name) => ({ name, path: `${p}/${name}` })), error: null })),
    add_folder_place: (a: Record<string, unknown>) => void (places.includes(a.path as string) || places.push(a.path as string)),
    create_folder: (a: Record<string, unknown>) => {
      (folders[a.location as string] ??= []).push(a.name as string);
      return `${a.location}/${a.name}`;
    },
  };
}
