// What a new worker of each mock project starts with (queue/prompt_size.rs): Harness is green, the marketing site
// amber and the billing API red. Production rules count only while the project's switch is on Production.
import type { Project } from "../util";
import type { PromptSource } from "../app/MainPane/promptSize";

const source = (name: string, bytes: number, lines: number): PromptSource => ({ name, bytes, lines });

const HARNESS_ADDS = [source("Worker instructions", 7_420, 96), source("Worker persona: coder", 3_597, 41), source("Rules from Settings", 2_310, 38), source("Project instructions", 140, 3)];
const MY_FILES = [source("~/.claude/CLAUDE.md", 1_020, 22), source("~/.claude/rules/naming.md", 512, 9)];
const PRODUCTION_RULES = source("Production rules", 1_380, 14);

const BY_PROJECT: Record<string, PromptSource[]> = {
  harness: [...HARNESS_ADDS, ...MY_FILES, source("harness/CLAUDE.md", 1_560, 14)],
  site: [
    ...HARNESS_ADDS,
    ...MY_FILES,
    source("marketing-site-with-a-very-long-folder-name/CLAUDE.md", 9_830, 212),
    source("marketing-site-with-a-very-long-folder-name/.claude/rules/content-style-guide.md", 4_210, 88),
  ],
  api: [...HARNESS_ADDS, ...MY_FILES, source("billing-api/CLAUDE.md", 32_768, 1_204), source("billing-api/CLAUDE.local.md", 2_048, 40), source("~/workspace/CLAUDE.md", 900, 17)],
};

export function promptSizeAnswers(projects: () => Project[]) {
  return {
    prompt_size: (a: Record<string, unknown>) => {
      const project = projects().find((p) => p.id === a.id);
      const sources = [...(BY_PROJECT[a.id as string] ?? HARNESS_ADDS), ...(project?.production ? [PRODUCTION_RULES] : [])];
      return sources.sort((x, y) => y.bytes - x.bytes);
    },
  };
}
