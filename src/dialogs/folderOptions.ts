export type FolderOptions = { location: string; folders: { name: string; path: string }[] };

// The folders whose name contains the typed text, leaving out the paths in `exclude`.
export function filterFolders(folders: FolderOptions["folders"], exclude: string[], typed: string) {
  return folders.filter((o) => !exclude.includes(o.path) && o.name.toLowerCase().includes(typed));
}

// The folder Enter adds: the highlighted one, or the only one left when none is.
export function findEnterFolder(matches: FolderOptions["folders"], active: number) {
  return matches[active] ?? (matches.length === 1 ? matches[0] : undefined);
}
