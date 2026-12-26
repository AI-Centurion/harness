// The mock's Raw prompt answers: a worker's or a conversation's copies for an agent with a session, else why there are
// none, for a GitHub runner or this Mac.
import { expect, test } from "vitest";
import { makeItem, makeProject } from "./fixtures";
import { rawPromptAnswer } from "./rawPrompt";
import type { DiffRow } from "../log/PromptColumns";

const claude = makeProject("p", "P");
const deepseek = makeProject("p", "P", { account_kind: "deepseek" });
const MAC = "The proxy saved no copy of this session's first request: it started with Trim prompts off, on a DeepSeek account, or in an older version of Harness.";
const GITHUB = "This agent ran on a GitHub runner before Harness trimmed prompts there, so no copies of its first request were kept.";

// The characters of one side's text: each of its lines and the line break after it.
const sideText = (rows: DiffRow[], side: "before" | "after") => rows.flatMap((r) => (r[side] === undefined ? [] : [`${r[side]}\n`])).join("");

function copies(item = makeItem({ worker_session_id: "s1" })) {
  const answer = rawPromptAnswer(item, claude);
  if (answer.kind !== "copies") throw new Error("no copies");
  return answer;
}

test("gives a worker with a session its copies, cut lines on the left only, each side counted", () => {
  const answer = copies();
  expect(answer.beforeCharacters).toBe(sideText(answer.rows, "before").length);
  expect(answer.afterCharacters).toBe(sideText(answer.rows, "after").length);
  expect(answer.beforeCharacters).toBeGreaterThan(answer.afterCharacters);
  expect(answer.rows[0]).toEqual({ kind: "same", before: "=== system 1 ===", after: "=== system 1 ===", source: "Claude Code's own" });
  expect(answer.rows[3]).toEqual({ kind: "cut", before: "# Memory" });
  expect(answer.rows.map((r) => r.source)).toContain("Worker instructions");
  expect(answer.rows.filter((r) => r.source === "Persona: coder").map((r) => r.after)).toEqual(["You write code on one item of a project's queue.", "Keep the change as small as does the whole job."]);
});

test("gives a conversation its own instructions and persona", () => {
  const sources = (item: Parameters<typeof copies>[0]) => copies(item).rows.map((r) => r.source);
  for (const item of [makeItem({ worker_session_id: "s1", state: "talking" }), makeItem({ worker_session_id: "s1", kind: "conversation" })]) {
    expect(sources(item)).toContain("Conversation instructions");
    expect(sources(item)).toContain("Persona: chat");
    expect(sources(item)).not.toContain("Worker instructions");
  }
});

test("says why there are no copies: no session, a DeepSeek account, or a run on GitHub", () => {
  const rebuilt = expect.stringContaining("===== Command line:");
  expect(rawPromptAnswer(makeItem(), claude)).toEqual({ kind: "noCopies", reason: MAC, text: rebuilt });
  expect(rawPromptAnswer(makeItem({ worker_session_id: "s1" }), deepseek)).toEqual({ kind: "noCopies", reason: MAC, text: rebuilt });
  expect(rawPromptAnswer(makeItem({ text: "Fix it\nWorker location: GitHub" }), claude)).toEqual({ kind: "noCopies", reason: GITHUB, text: rebuilt });
  expect(rawPromptAnswer(undefined, undefined)).toEqual({ kind: "noCopies", reason: MAC, text: rebuilt });
  expect(rawPromptAnswer(makeItem({ worker_session_id: "s1" }), undefined).kind).toBe("copies");
});
