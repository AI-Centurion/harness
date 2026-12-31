import type { PullRequestDiff } from "../diff/types";

type DiffFile = PullRequestDiff["files"][number];

// A README of a stack, its text at the pull request's head commit (`pull_request_text`): a long table of modules with
// one row changed, and a section added at the end.
const modules = Array.from({ length: 20 }, (_, n) => `distribution_site${n + 1}`);
const moduleRow = (name: string, version: string) => `| ${name} | ../../modules/cloudfront-distribution | ${version} |`;
const headLines = [
  "# CloudFront stack",
  "",
  "Builds the [distributions][cf] for each site.",
  "",
  "## Providers",
  "",
  "| Name | Version |",
  "|------|---------|",
  "| aws | n/a |",
  "",
  "## Modules",
  "",
  "| Name | Source | Version |",
  "|------|--------|---------|",
  ...modules.map((m) => moduleRow(m, m === "distribution_site12" ? "2.1" : "n/a")),
  "",
  "## Updating these docs",
  "",
  "Run `render-docs` after changing a module; it rewrites the tables above.",
  "",
  "- Keep text below the end marker.",
  "- See the [CloudFront guide][cf].",
  "",
  "[cf]: https://docs.aws.amazon.com/cloudfront/",
  "",
];
export const README_TEXT = headLines.join("\n");

// Site 12's row changed its version, and the "Updating these docs" section is new, up to the link definition.
const changedRow = headLines.indexOf(moduleRow("distribution_site12", "2.1")) + 1;
const [firstAdded, lastAdded] = [headLines.indexOf("## Updating these docs"), headLines.indexOf("[cf]: https://docs.aws.amazon.com/cloudfront/") - 1];
const context = (line: number, old: number) => ({ kind: "ctx" as const, text: ` ${headLines[line - 1]}`, old, new: line });
export const README_FILE: DiffFile = {
  path: "stacks/cloudfront/README.md",
  from: "stacks/cloudfront/README.md",
  status: "",
  binary: false,
  add: lastAdded - firstAdded + 2,
  del: 1,
  left: 0,
  lines: [
    { kind: "hunk", text: `@@ -${changedRow - 1},3 +${changedRow - 1},3 @@` },
    context(changedRow - 1, changedRow - 1),
    { kind: "del", text: `-${moduleRow("distribution_site12", "n/a")}`, old: changedRow },
    { kind: "add", text: `+${headLines[changedRow - 1]}`, new: changedRow },
    context(changedRow + 1, changedRow + 1),
    { kind: "hunk", text: `@@ -${firstAdded - 1},2 +${firstAdded - 1},${lastAdded - firstAdded + 3} @@` },
    context(firstAdded - 1, firstAdded - 1),
    ...headLines.slice(firstAdded - 1, lastAdded).map((text, i) => ({ kind: "add" as const, text: `+${text}`, new: firstAdded + i })),
    context(lastAdded + 1, firstAdded),
  ],
};
