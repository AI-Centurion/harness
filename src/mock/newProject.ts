// The new-project scenario: busy-queue with one more project, Recipe app, that has no context yet and is selected.
// Every folder the Add project context dialog offers, and every repository it clones, comes with two open pull
// requests, so the sidebar's groups fill once the first context is added.
import type { Project, PullRequest } from "../util";
import { makePr, makeProject } from "./fixtures";

export const NEW_PROJECT_ID = "recipes";

export const newProject = (): Project => makeProject(NEW_PROJECT_ID, "Recipe app", { project_contexts: [] });

// Where the dialog's folders and clones go: the mock's folders location (ipc.ts), its folders, the last part of its
// repository suggestions, and the folder its picker returns.
const WORKSPACE = "/Users/me/workspace";
const FOLDERS = ["harness", "billing-api", "widgets", "notes", "sketches", "gadgets", "sketchbook"].map((name) => `${WORKSPACE}/${name}`);

// Two open pull requests for each folder the scenario's project can be given.
export function newProjectPullRequests(): Record<string, PullRequest[]> {
  const prs = (folder: string) => [
    makePr(1, { title: "Add a shopping list built from the week's recipes", headRefName: "shopping-list", url: `https://github.com/acme/${folder}/pull/1` }),
    makePr(2, { title: "Scale ingredient amounts by servings", headRefName: "scale-servings", url: `https://github.com/acme/${folder}/pull/2`, readyToMerge: false }),
  ];
  return Object.fromEntries([...FOLDERS, "/Users/me/Desktop/sketchbook"].map((path) => [path, prs(path.split("/").pop()!)]));
}
