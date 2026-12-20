// The file trees' commands: every folder holds a README.md, logo.png, a src folder with main.ts, and notes.local.txt.
// Each text file reads as a line naming it; logo.png is a drawn square (`mockImage`). Every file but notes.local.txt has a page on GitHub, so the file viewer shows its
// GitHub button for the others and not for that one.
import type { DirEntry } from "../files";

type Args = Record<string, unknown>;

export const UNPUSHED_FILE = "notes.local.txt";

function browse(dir: string): DirEntry[] {
  if (dir.endsWith("/src")) return [{ name: "main.ts", path: `${dir}/main.ts`, dir: false }];
  return [
    { name: "src", path: `${dir}/src`, dir: true },
    { name: "README.md", path: `${dir}/README.md`, dir: false },
    { name: "logo.png", path: `${dir}/logo.png`, dir: false },
    { name: UNPUSHED_FILE, path: `${dir}/${UNPUSHED_FILE}`, dir: false },
  ];
}

// The GitHub page of `path`, keeping its last two segments as the path in the repository.
function githubUrl(path: string) {
  if (path.endsWith(`/${UNPUSHED_FILE}`)) return null;
  return `https://github.com/acme/widgets/blob/main/${path.split("/").slice(-2).join("/")}`;
}

// A square image, as a `data:` URL, in a colour picked from `key`, so two versions of an image look different.
export function mockImage(key: string) {
  const hue = [...key].reduce((h, c) => (h * 31 + c.charCodeAt(0)) % 360, 0);
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="160" height="160"><rect width="160" height="160" fill="hsl(${hue} 60% 55%)"/></svg>`;
  return `data:image/svg+xml;base64,${btoa(svg)}`;
}

export function fileAnswers() {
  return {
    browse_files: (a: Args) => browse(a.dir as string),
    read_file: (a: Args) => ({ text: `# ${(a.path as string).split("/").pop()}\n\nA file in the mock back end.\n`, truncated: false }),
    read_file_image: (a: Args) => mockImage(a.path as string),
    pull_request_file_image: (a: Args) => mockImage(`${a.reference as string}:${a.path as string}`),
    file_github_url: (a: Args) => githubUrl(a.path as string),
  };
}
