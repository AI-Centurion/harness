import { fireEvent, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { item, show, settle, li, btn, quiet } from "./QueueColumn.helpers";
import { GITHUB_MARK } from "../icons";

test("a working row shows its badges and opens its brief, agent and pull request", () => {
  const w = item({ id: 7, state: "working", model: "opus", persona: "dev", size: "large", description: "Build" });
  const { p } = show({ items: [w] });
  const row = li(7);
  expect(row.className).toBe("queue-item working");
  expect(row.dataset.movable).toBeUndefined();
  const badges = [...row.querySelectorAll(".queue-lead .queue-badge")];
  expect(badges.map((b) => [b.textContent, b.className])).toEqual([
    ["opus", "queue-badge model"],
    ["dev", "queue-badge"],
    ["large", "queue-badge"],
  ]);
  expect(within(row).queryByRole("combobox")).toBeNull();
  fireEvent.click(btn("Ticket", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(7, true);
  fireEvent.click(btn("Agent", row));
  expect(p.onOpen).toHaveBeenLastCalledWith(7);
  expect((btn("PR", row) as HTMLButtonElement).disabled).toBe(true);
  const title = btn("T7 Build", row);
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(3);
  expect(p.onOpen).toHaveBeenLastCalledWith(7);
});

const enabled = (name: string, row: HTMLElement) => !(btn(name, row) as HTMLButtonElement).disabled;

const orbed = (row: HTMLElement) => [...row.querySelectorAll<HTMLButtonElement>("button.queue-brief")].filter((b) => b.querySelector(".link-orb:not(.spare)")).map((b) => b.textContent);

test("a queued row has Brief with the orb, and Agent and PR disabled", () => {
  show({ items: [item({ id: 20, state: "queued" })] });
  const row = li(20);
  expect([...row.querySelectorAll("button.queue-brief")].map((b) => b.textContent)).toEqual(["Ticket", "Agent", "PR"]);
  expect([enabled("Ticket", row), enabled("Agent", row), enabled("PR", row)]).toEqual([true, false, false]);
  expect(orbed(row)).toEqual(["Ticket"]);
  // The orb marks what a click opens; with nothing of this ticket in the pane, no link is current.
  expect(btn("Ticket", row).getAttribute("aria-current")).toBeNull();
  expect(btn("Agent", row).getAttribute("aria-current")).toBeNull();
});

test("every link has an orb slot before its icon, filled on the target only, and the links are the card's last child", () => {
  show({ items: [item({ id: 20, state: "queued" })] });
  const row = li(20);
  const buttons = [...row.querySelectorAll("button.queue-brief")];
  expect(buttons.map((b) => b.firstElementChild!.className)).toEqual(["link-orb", "link-orb spare", "link-orb spare"]);
  expect(buttons.map((b) => b.children[1].tagName)).toEqual(["svg", "svg", "svg"]);
  expect(row.lastElementChild!.classList.contains("queue-links")).toBe(true);
  expect(row.querySelector(".queue-body .queue-links")).toBeNull();
});

test("a working row has the orb on Agent", () => {
  show({ items: [item({ id: 21, state: "working" })] });
  expect(orbed(li(21))).toEqual(["Agent"]);
  expect(enabled("Agent", li(21))).toBe(true);
});

test("a review row with a pull request has the orb on PR #n", () => {
  show({ items: [item({ id: 22, state: "review", pr_number: 9, pr_folder: "/r" })] });
  expect(orbed(li(22))).toEqual(["PR #9"]);
  expect(enabled("PR #9", li(22))).toBe(true);
});

test("a review row without a pull request has the orb on Brief", () => {
  show({ items: [item({ id: 25, state: "review" })] });
  expect(orbed(li(25))).toEqual(["Ticket"]);
});

test("a triaging or failed row has all three buttons, with Brief disabled", () => {
  show({ items: [item({ id: 23, state: "triaging" }), item({ id: 24, state: "failed" })] });
  for (const id of [23, 24]) {
    expect([...li(id).querySelectorAll("button.queue-brief")].map((b) => b.textContent)).toEqual(["Ticket", "Agent", "PR"]);
    expect([enabled("Ticket", li(id)), enabled("Agent", li(id)), enabled("PR", li(id))]).toEqual([false, false, false]);
  }
});

test("a clarify row enables Agent, and a button click does not open the card", () => {
  const { p } = show({ items: [item({ id: 26, state: "clarify" })] });
  fireEvent.click(btn("Agent", li(26)));
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  expect(p.onOpen).toHaveBeenLastCalledWith(26);
});

test("a working row without badges shows none", () => {
  show({ items: [item({ id: 7, state: "working" })] });
  expect(li(7).querySelectorAll(".queue-lead .queue-badge")).toHaveLength(0);
});

test("a pull request on this Mac opens in Harness", () => {
  const w = item({ id: 8, state: "checks", pr_number: 42, pr_folder: "/repo", pr_url: "https://x/42", description: "PR item" });
  const { p } = show({ items: [w] });
  const row = li(8);
  expect(row.querySelector(".queue-state")!.textContent).toBe("Checks running");
  fireEvent.click(btn("PR #42", row));
  expect(p.onPr).toHaveBeenLastCalledWith(42, "/repo");
  const title = btn("T8 PR item", row);
  expect(title.closest("li")!.title).toBe("Show the pull request");
  fireEvent.click(title);
  expect(p.onPr).toHaveBeenCalledTimes(2);
  expect(p.onOpen).not.toHaveBeenCalled();
  expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("open_url", expect.anything());
});

test("a working row with a pull request opens its agent, and the PR button opens the pull request", () => {
  const { p } = show({ items: [item({ id: 11, state: "working", pr_number: 45, pr_folder: "/repo", description: "Busy" })] });
  const title = btn("T11 Busy", li(11));
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenLastCalledWith(11);
  expect(p.onPr).not.toHaveBeenCalled();
  fireEvent.click(btn("PR #45", li(11)));
  expect(p.onPr).toHaveBeenLastCalledWith(45, "/repo");
});

test("a checks row without a pull request opens its agent", () => {
  const { p } = show({ items: [item({ id: 12, state: "checks", description: "Pushing" })] });
  const title = btn("T12 Pushing", li(12));
  expect(title.closest("li")!.title).toBe("Show the agent");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenLastCalledWith(12);
});

test("a clarify row opens its conversation", () => {
  const { p } = show({ items: [item({ id: 13, state: "clarify", description: "Unclear" })] });
  const title = btn("T13 Unclear", li(13));
  expect(title.closest("li")!.title).toBe("Show the conversation");
  fireEvent.click(title);
  expect(p.onOpen).toHaveBeenCalledTimes(1);
  expect(p.onOpen).toHaveBeenLastCalledWith(13);
});

test("a waiting-to-merge row opens its pull request, or the browser when its repository is not a project folder", () => {
  const { p } = show({
    items: [
      item({ id: 14, state: "review", pr_number: 46, pr_folder: "/repo", pr_url: "https://x/46", description: "Merge me" }),
      item({ id: 15, state: "review", pr_number: 47, pr_url: "https://x/47", description: "Elsewhere" }),
      item({ id: 16, state: "review", description: "No PR" }),
    ],
  });
  expect(li(14).title).toBe("Show the pull request");
  fireEvent.click(btn("T14 Merge me", li(14)));
  expect(p.onPr).toHaveBeenLastCalledWith(46, "/repo");
  expect(p.onOpen).not.toHaveBeenCalled();
  fireEvent.click(btn("T15 Elsewhere", li(15)));
  expect(p.onPr).toHaveBeenCalledTimes(1);
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://x/47" });
  expect(li(16).title).toBe("Show the ticket");
  fireEvent.click(btn("T16 No PR", li(16)));
  expect(p.onOpen).toHaveBeenLastCalledWith(16, true);
});

test("a pull request elsewhere opens in the browser, and one with neither does nothing", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) => {
    if (cmd === "open_url") throw new Error("no");
    return quiet(cmd);
  });
  const { p } = show({ items: [item({ id: 9, state: "working", pr_number: 43, pr_url: "https://x/43" }), item({ id: 10, state: "working", pr_number: 44 })] });
  fireEvent.click(btn("PR #43", li(9)));
  await settle();
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://x/43" });
  fireEvent.click(btn("PR #44", li(10)));
  await settle();
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_url")).toHaveLength(1);
  expect(p.onPr).not.toHaveBeenCalled();
});

test("GitHub and Jira show under Ticket only on a ticket linked to an issue, and each opens its issue", () => {
  const github = item({ id: 30, state: "queued", issue_url: "https://github.com/me/h/issues/1" });
  const jira = item({ id: 31, state: "queued", jira_url: "https://acme.atlassian.net/browse/WEB-1" });
  const { p } = show({ items: [github, jira] });
  const labels = (row: HTMLElement) => [...row.querySelectorAll("button.queue-brief")].map((b) => b.textContent);
  expect(labels(li(30))).toEqual(["Ticket", "GitHub", "Agent", "PR"]);
  expect(labels(li(31))).toEqual(["Ticket", "Jira", "Agent", "PR"]);
  fireEvent.click(btn("GitHub", li(30)));
  expect(p.onIssue).toHaveBeenLastCalledWith(github, "github");
  fireEvent.click(btn("Jira", li(31)));
  expect(p.onIssue).toHaveBeenLastCalledWith(jira, "jira");
  expect(p.onOpen).not.toHaveBeenCalled();
});

test("the Agent button has GitHub's mark when that agent is on a GitHub runner", () => {
  show({ items: [item({ id: 40, state: "working" }), item({ id: 41, state: "working", agent_on_github: true })] });
  const icon = (id: number) => btn("Agent", li(id)).querySelector("svg path")!.getAttribute("d");
  expect(icon(41)).toBe(GITHUB_MARK);
  expect(icon(40)).not.toBe(GITHUB_MARK);
});

test("a row kept in review after its pull request merged says Merged", () => {
  show({ items: [item({ id: 42, state: "review", pr_number: 9, pr_merged: true })] });
  expect(li(42).querySelector(".queue-state")!.textContent).toBe("Merged");
});
