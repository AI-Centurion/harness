import { type Asked } from "../util";
import { type Hunk } from "./LogDiff";

// The agent a LogView shows: a queue worker, a conversation or a helper run.
export type LogAgent = {
  name: string;
  // Its own name, as pesky-lory; none for an agent without one.
  agentName?: string | null;
  // Whether it runs on a GitHub runner.
  onGitHub?: boolean;
  // When GitHub ends its job (Unix seconds); none on this Mac or once its run ended.
  githubEndsAt?: number | null;
  working: boolean;
  // Whether Claude Code is compacting its conversation, which the working row then says.
  compacting?: boolean;
  // The model of its last assistant turn, and the tokens that turn sent; null with no transcript.
  model?: string | null;
  tokens?: number | null;
  // The size of its context window in tokens, as Claude Code last reported it; null while not known.
  contextWindow?: number | null;
  // The agent's own tmux pane (`%<number>`) while tmux lists it, where the message field types; null otherwise.
  pane?: string | null;
  persona?: string | null;
  asked?: Asked | null;
};

// One piece of an agent's log, as `transcript_log` returns it.
export type Entry = { key: string; time: string | null } & (
  // `auto`: Harness wrote it (a queue instruction, a nudge), not the user.
  | { kind: "task" | "message"; text: string; auto?: boolean }
  | { kind: "text"; text: string }
  | { kind: "tool"; name: string; arg: string; diff?: Hunk[]; result?: string }
  | { kind: "answered"; questions: { header: string; question: string; answer: string }[] }
  | { kind: "interrupted" }
  // Claude Code compacted the conversation here: the agent goes on from a summary of the rows above.
  | { kind: "compacted" }
);
