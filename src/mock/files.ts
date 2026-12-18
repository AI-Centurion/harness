// The file trees' commands: every folder holds a README.md, a src folder with main.ts, and notes.local.txt. Each
// file reads as a line naming it. Every file but notes.local.txt has a page on GitHub, so the file viewer shows its
// GitHub button for the others and not for that one.
import type { DirEntry } from "../files";

type Args = Record<string, unknown>;

export const UNPUSHED_FILE = "notes.local.txt";

function browse(dir: string): DirEntry[] {
  if (dir.endsWith("/src")) return [{ name: "main.ts", path: `${dir}/main.ts`, dir: false }];
  return [
    { name: "src", path: `${dir}/src`, dir: true },
    { name: "README.md", path: `${dir}/README.md`, dir: false },
    { name: UNPUSHED_FILE, path: `${dir}/${UNPUSHED_FILE}`, dir: false },
  ];
}

// The GitHub page of `path`, keeping its last two segments as the path in the repository.
function githubUrl(path: string) {
  if (path.endsWith(`/${UNPUSHED_FILE}`)) return null;
  return `https://github.com/acme/widgets/blob/main/${path.split("/").slice(-2).join("/")}`;
}

export function fileAnswers() {
  return {
    browse_files: (a: Args) => browse(a.dir as string),
    read_file: (a: Args) => ({ text: `# ${(a.path as string).split("/").pop()}\n\nA file in the mock back end.\n`, truncated: false }),
    file_github_url: (a: Args) => githubUrl(a.path as string),
  };
}
