import { baseName } from "../util";
import { type AddedFile, type FileBlock, type ImportantFile } from "./types";

// The global CLAUDE.md is in every folder's list: it is listed once, with no folder name.
export function collectFoundFiles(filesBy: Record<string, { label: string; path: string }[] | string>, cwds: string[]): ImportantFile[] {
  return cwds
    .flatMap((cwd) => {
      const f = filesBy[cwd];
      return Array.isArray(f) ? f.map((e) => ({ ...e, cwd })) : [];
    })
    .filter((f, i, all) => all.findIndex((g) => g.path === f.path) === i);
}

// A file the folders already list (the global CLAUDE.md, a top-level .md) shows once, as theirs.
export function listAddedFiles(addedFiles: string[] | undefined, files: ImportantFile[], cwds: string[]): AddedFile[] {
  return (addedFiles ?? [])
    .filter((path) => !files.some((f) => f.path === path))
    .map((path) => ({ path, label: baseName(path), cwd: cwds.find((c) => path.startsWith(c + "/")) }));
}

// With several contexts the files sit under a heading per context; the rest (the global CLAUDE.md) go last, unheaded.
export function groupFilesByFolder(multi: boolean, cwds: string[], files: ImportantFile[], addedRows: AddedFile[], label: (cwd: string) => string): FileBlock[] {
  if (!multi) return [{ heading: "", found: files, added: addedRows }];
  return [
    ...cwds.map((c) => ({ heading: label(c), found: files.filter((f) => f.cwd === c && f.path.startsWith(c + "/")), added: addedRows.filter((f) => f.cwd === c) })),
    { heading: "", found: files.filter((f) => !f.path.startsWith(f.cwd + "/")), added: addedRows.filter((f) => !f.cwd) },
  ].filter((b) => b.found.length + b.added.length > 0);
}
