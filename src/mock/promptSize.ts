// What an agent started with (queue/prompt_size.rs), green by default; `&promptSize=amber` or `&promptSize=red` in the
// address of /mock.html shows the larger lists. A conversation lists its own instructions and persona; production
// rules count only for an item of a project set to Production; an agent with no session yet is counted from the files.
import type { Project, QueueItem } from "../util";
import type { PromptSize, PromptSource } from "../log/promptSize";

const source = (name: string, characters: number, lines: number): PromptSource => ({ name, characters, lines });

const SETTINGS = [source("Rules from Settings", 2_250, 38), source("Project instructions", 138, 3)];
const WORKER = [source("Worker instructions", 7_310, 96), source("Persona: coder", 3_540, 41), source("First message", 1_480, 22)];
const CONVERSATION = [source("Conversation instructions", 4_120, 61), source("Persona: chat", 1_960, 27), source("First message", 210, 3)];
const MY_FILES = [source("~/.claude/CLAUDE.md", 1_000, 22), source("~/.claude/rules/naming.md", 505, 9)];
const PRODUCTION_RULES = source("Production rules", 1_360, 14);

const FILES_BY_LEVEL: Record<string, PromptSource[]> = {
  green: [...MY_FILES, source("harness/CLAUDE.md", 1_530, 14)],
  amber: [
    ...MY_FILES,
    source("marketing-site-with-a-very-long-folder-name/CLAUDE.md", 9_640, 212),
    source("marketing-site-with-a-very-long-folder-name/.claude/rules/content-style-guide.md", 4_150, 88),
  ],
  red: [...MY_FILES, source("billing-api/CLAUDE.md", 32_100, 1_204), source("web/CLAUDE.md", 2_010, 40), source("~/workspace/CLAUDE.md", 890, 17)],
};

// A conversation, as the mock's items mark one: talking, or of kind conversation.
export const isConversation = (item: QueueItem | undefined) => item?.state === "talking" || item?.kind === "conversation";

export function promptSizeAnswers(items: () => QueueItem[], projects: () => Project[], search = location.search) {
  const level = String(new URLSearchParams(search).get("promptSize"));
  const files = Object.hasOwn(FILES_BY_LEVEL, level) ? FILES_BY_LEVEL[level] : FILES_BY_LEVEL.green;
  return {
    prompt_size: (a: Record<string, unknown>): PromptSize => {
      const item = items().find((i) => i.id === a.itemId);
      const production = projects().find((p) => p.id === item?.project_id)?.production;
      const own = isConversation(item) ? CONVERSATION : WORKER;
      const sources = [...SETTINGS, ...own, ...files, ...(production ? [PRODUCTION_RULES] : [])];
      return { sources: sources.sort((x, y) => y.characters - x.characters), saved: !!item?.worker_session_id };
    },
  };
}
