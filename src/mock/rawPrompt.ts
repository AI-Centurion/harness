// An agent's Raw prompt tab (worker_files.rs `raw_prompt`): a worker's or a conversation's first request before and
// after the proxy trimmed it, each line after it labelled with its source; for an agent with no session yet, why there
// are no copies and the rebuilt text.
import type { Project, QueueItem } from "../util";
import type { RawPromptAnswer } from "../log/RawPrompt";
import type { DiffRow } from "../log/PromptColumns";
import { workerLocation } from "../util/workerLocation";
import { isConversation } from "./promptSize";

const OWN = "Claude Code's own";

// Rows of `kind` for `lines`, from `source` when they are on the after side. The fixtures add no lines, so every row
// has a line before trimming.
function rows(kind: "same" | "cut", source: string | undefined, lines: string[]): DiffRow[] {
  return lines.map((line) => ({
    kind,
    before: line,
    ...(kind === "cut" ? {} : { after: line, source }),
  }));
}

function firstRequest(own: { name: string; lines: string[] }, persona: string[], first: string[]): DiffRow[] {
  return [
    ...rows("same", OWN, ["=== system 1 ===", "You are Claude Code, Anthropic's official CLI for Claude.", ""]),
    ...rows("cut", undefined, ["# Memory", "You have a persistent, file-based memory system at ~/.claude/projects/memory/.", "Save what you learn about the user there.", ""]),
    ...rows("same", OWN, ["# Tone and style", "Be concise and direct.", "=== system 2 ==="]),
    ...rows("same", "Rules from Settings", ["# How to work in this project", "", "Never commit directly to the default branch.", "Keep pull request descriptions short."]),
    ...rows("same", "Project instructions", ["## Instructions for this project", "", "- When the work is done, run the clean-code skill on the code you changed."]),
    ...rows("same", "Production rules", ["## Production quality", "A pull request that changes the user interface includes screenshots of the change."]),
    ...rows("same", own.name, own.lines),
    ...rows("same", OWN, ["=== user message 1 ===", "<system-reminder>", "Contents of /Users/me/workspace/harness/CLAUDE.md (project instructions, checked into the codebase):"]),
    ...rows("same", "harness/CLAUDE.md", ["# Harness", "", "## Releases", "- Every push to `main` is released and tagged; never push a tag."]),
    ...rows("same", OWN, ["</system-reminder>"]),
    ...rows("cut", undefined, ["<system-reminder>", "Attribution for git commits you create: end each message with Co-Authored-By.", "</system-reminder>"]),
    ...rows("same", OWN, ["<system-reminder>"]),
    ...rows("same", persona[0], persona.slice(1)),
    ...rows("same", OWN, ["</system-reminder>"]),
    ...rows("same", "First message", first),
    ...rows("same", OWN, ["=== tools ==="]),
    ...rows("cut", undefined, ["Agent", "Workflow", "ScheduleWakeup"]),
    ...rows("same", OWN, ["Bash", "Edit", "Read", "Write", "Glob", "Grep"]),
  ];
}

const WORKER = firstRequest(
  { name: "Worker instructions", lines: ["## Your job", "Your message gives the item number and the brief.", "- Before anything else, run `harness-command worktree`."] },
  ["Persona: coder", "You write code on one item of a project's queue.", "Keep the change as small as does the whole job."],
  ["Item number: 84", "", "Add a dark mode switch to Settings.", "Worker location: Local Mac"],
);

const CONVERSATION = firstRequest(
  { name: "Conversation instructions", lines: ["## This conversation", "You talk with the user about their project. You change no files unless they ask."] },
  ["Persona: chat", "You are a thoughtful colleague who answers questions about the codebase."],
  ["Let's talk about the queue's design: should items wait for each other?"],
);

const characters = (side: "before" | "after", list: DiffRow[]) => list.reduce((n, r) => n + (r[side]?.length ?? -1) + 1, 0);

const copies = (list: DiffRow[]): RawPromptAnswer => ({ kind: "copies", beforeCharacters: characters("before", list), afterCharacters: characters("after", list), rows: list });

const REBUILT = [
  "===== Command line: /Users/me/Library/Application Support/dev.harness.desktop/launch-91.sh =====",
  "",
  "exec claude --session-id 0b5c --append-system-prompt-file worker-rules-91.md",
  "",
  "===== /Users/me/workspace/harness/CLAUDE.md =====",
  "",
  "# Harness",
].join("\n");

const MAC_REASON =
  "The proxy saved no copy of this session's first request: it started with Trim prompts off, on a DeepSeek account, or in an older version of Harness.";
const GITHUB_REASON = "This agent ran on a GitHub runner before Harness trimmed prompts there, so no copies of its first request were kept.";

// The answer for `item` in `project`: copies for an agent with a session, a conversation's own; none for one on a
// DeepSeek account, whose requests the proxy does not trim, or with no session yet, with the reason.
export function rawPromptAnswer(item: QueueItem | undefined, project: Project | undefined): RawPromptAnswer {
  if (item?.worker_session_id && project?.account_kind !== "deepseek") return copies(isConversation(item) ? CONVERSATION : WORKER);
  const reason = item && workerLocation(item.text) === "GitHub" ? GITHUB_REASON : MAC_REASON;
  return { kind: "noCopies", reason, text: REBUILT };
}
