import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { LogView } from "../log";
import { transcriptLog, backend, settle, logOf } from "./log.helpers";

test("a compaction shows as a divider between the turns before and after it, with nothing to copy", async () => {
  const said = (key: string, text: string) => ({ key, time: null, kind: "text", text });
  await logOf([said("a", "Before"), { key: "c", time: null, kind: "compacted" }, said("b", "After")]);
  const rows = [...document.querySelectorAll(".log-row")];
  expect(rows.map((r) => r.textContent)).toEqual([expect.stringContaining("Before"), "Conversation compacted", expect.stringContaining("After")]);
  expect(rows[1].querySelector(".log-gap.log-compacted")).not.toBeNull();
  expect(rows[1].querySelector("button")).toBeNull();
});

test("a message Harness wrote shows purple and says so; one the user typed does not", async () => {
  await logOf([
    { key: "t", time: null, kind: "task", text: "Do the task", auto: true },
    { key: "a", time: null, kind: "message", text: "Checks failed", auto: true },
    { key: "m", time: null, kind: "message", text: "Typed" },
  ]);
  const messages = [...document.querySelectorAll(".log-message")];
  expect(messages.map((m) => [m.className, m.querySelector(".log-from")!.textContent])).toEqual([
    ["log-message auto", "Task from Harness"],
    ["log-message auto", "Message from Harness"],
    ["log-message", "Message"],
  ]);
  expect(messages[2].querySelector("details")).toBeNull();
});

test("a message Harness wrote is folded to its first line, with the whole text inside, unless that line is all of it", async () => {
  const long = "x".repeat(100);
  await logOf([
    { key: "w", time: null, kind: "message", text: "\nWoken by waker.sh\n\nCheck the **servers**.", auto: true },
    { key: "l", time: null, kind: "message", text: long, auto: true },
    { key: "s", time: null, kind: "message", text: "Checks failed", auto: true },
  ]);
  const [woken, cut] = [...document.querySelectorAll<HTMLDetailsElement>(".log-message.auto details")];
  expect(document.querySelectorAll(".log-message.auto details")).toHaveLength(2);
  expect(document.querySelectorAll(".log-message.auto")[2].textContent).toBe("Message from HarnessChecks failed");
  expect(woken.open).toBe(false);
  expect(woken.querySelector("summary")!.textContent).toBe("Woken by waker.sh");
  expect(woken.querySelector("strong")!.textContent).toBe("servers");
  expect(cut.querySelector("summary")!.textContent).toBe(`${"x".repeat(79)}…`);
  expect(cut.textContent).toContain(long);
});

test("a named agent's replies show its name; an unnamed agent's show none", async () => {
  const reply = { key: "r", time: null, kind: "text", text: "Done." };
  localStorage.setItem("trail:log:s1", "false");
  backend({ transcript_log: transcriptLog(() => [reply]) });
  const page = render(<LogView sessionId="s1" transcript="s1" agent={{ name: "Fix it", agentName: "pesky-lory", working: false, pane: "%7" }} />);
  await settle();
  expect(document.querySelector(".log-text .log-from")!.textContent).toBe("pesky-lory");
  page.unmount();
  await logOf([reply]);
  expect(document.querySelector(".log-text")!.textContent).toBe("Done.");
  expect(document.querySelector(".log-text .log-from")).toBeNull();
});

test("a Slack conversation's Claude has Post to Slack under each reply, which posts it there; other conversations have none", async () => {
  const reply = { key: "r", time: null, kind: "text", text: "Fixed: the retry job ran twice." };
  const thread = { id: 1, agent_item: 117, reply_to: "thread" };
  const posted: unknown[] = [];
  localStorage.setItem("trail:log:s1", "false");
  backend({ transcript_log: transcriptLog(() => [reply]), slack_threads: () => [thread], slack_post_reply: (a: unknown) => void posted.push(a) });
  const agent = { name: "Slack: billing", agentName: "", working: false, pane: "%7" };
  const page = render(<LogView sessionId="s1" transcript="s1" agent={agent} conversation itemId={117} />);
  fireEvent.click(await screen.findByRole("button", { name: "Post to Slack" }));
  await screen.findByRole("button", { name: "Posted to Slack" });
  expect(posted).toEqual([{ id: 1, text: "Fixed: the retry job ran twice.", images: [] }]);
  page.unmount();
  render(<LogView sessionId="s1" transcript="s1" agent={agent} conversation itemId={118} />);
  await settle();
  expect(screen.queryByRole("button", { name: "Post to Slack" })).toBeNull();
});
