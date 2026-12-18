import { expect, test } from "vitest";
import { fileAnswers, UNPUSHED_FILE } from "./files";

const files = fileAnswers();

test("lists the same small tree under every folder", () => {
  expect(files.browse_files({ dir: "/w" })).toEqual([
    { name: "src", path: "/w/src", dir: true },
    { name: "README.md", path: "/w/README.md", dir: false },
    { name: UNPUSHED_FILE, path: `/w/${UNPUSHED_FILE}`, dir: false },
  ]);
  expect(files.browse_files({ dir: "/w/src" })).toEqual([{ name: "main.ts", path: "/w/src/main.ts", dir: false }]);
  expect(files.read_file({ path: "/w/README.md" })).toEqual({ text: "# README.md\n\nA file in the mock back end.\n", truncated: false });
});

test("gives every file but the unpushed one a GitHub page", () => {
  expect(files.file_github_url({ path: "/home/me/w/src/main.ts" })).toBe("https://github.com/acme/widgets/blob/main/src/main.ts");
  expect(files.file_github_url({ path: `/w/${UNPUSHED_FILE}` })).toBeNull();
});
