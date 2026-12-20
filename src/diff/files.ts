// Where a file's whole content comes from: the repository's folder, the pull request's head commit and its base branch,
// and the pull request's number, which a branch's file has none of.
export type FileSource = { cwd: string; head: string; base: string; number?: number };

export const isMarkdown = (path: string) => /\.(md|markdown)$/i.test(path);
export const isImage = (path: string) => /\.(png|jpe?g|gif|webp|svg)$/i.test(path);
