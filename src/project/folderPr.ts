import { type PullRequest } from "../util";

// A pull request with the folder of the repository it belongs to; numbers repeat across repositories.
export type FolderPr = PullRequest & { cwd: string };
export const prKey = (p: FolderPr) => `${p.cwd}#${p.number}`;
