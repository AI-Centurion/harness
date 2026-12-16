import { type ReactNode } from "react";
import { type Repo, useVerdicts, workOn } from "../util";

// Slides open under the selected row: the project's queue workers, the project's folders (for the project row),
// then, merged across `cwds`, the pull requests of their repositories, their Markdown and CLAUDE.md
// files, the repositories' branches (less those with an open pull request) and linked working trees.
// With more than one folder each row starts with its repository's folder name.
export type FolderRepo = Repo & { cwd: string };
export type ImportantFile = { label: string; path: string; cwd: string };
export type AddedFile = { label: string; path: string; cwd: string | undefined };
export type FileBlock = { heading: string; found: ImportantFile[]; added: AddedFile[] };
export type Verdicts = ReturnType<typeof useVerdicts>;
export type AgentWork = ReturnType<typeof workOn>[number];
// A working tree row with the files under it, which its button shows and hides.
export type FileTrees = { expandLabel: (path: string, name: ReactNode) => ReactNode; fileTree: (path: string) => ReactNode };
