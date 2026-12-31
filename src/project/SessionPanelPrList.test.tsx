import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { prCache } from "../util";
import { backend, folder, pr, worker, panel, findPrRow, prList, prButton, marks, status, settle, prErrors } from "./SessionPanel.helpers";

const OPEN = "Open pull request, not ready to merge";

test("shows Loading… and no pull request until the folder's repository answers", async () => {
  backend({ git_repo: () => new Promise(() => {}), pull_requests: () => [pr(1)] });
  panel();
  expect(screen.getByText("Loading…")).toBeTruthy();
  await settle();
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect(screen.queryByText("b1")).toBeNull();
});

test("Loading… goes once the folder's repository answers", async () => {
  backend({ pull_requests: () => [pr(1)] });
  panel();
  await findPrRow("b1");
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("Loading… goes once the list fails, also before the folder's repository answers", async () => {
  backend({ git_repo: () => new Promise(() => {}), pull_requests: () => Promise.reject("gh: GitHub is down") });
  panel();
  await waitFor(() => expect(prErrors()).toEqual(["r gh: GitHub is down"]));
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("a folder's repository error shows on the heading's warning with the folder's name, in place of Loading…", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => {
      if (cwd === b) throw "not a git repository";
      return { worktrees: [], branches: [] };
    },
  });
  panel({ cwds: [a, b] });
  await waitFor(() => expect(prErrors()).toEqual(["beta not a git repository"]));
  expect(screen.queryByText("Loading…")).toBeNull();
});

test("lists pull requests that change the same file first, with each row's marks", async () => {
  const cwd = folder("r");
  backend({
    pull_requests: () => [
      pr(1, { checks: { state: "failed", failing: ["lint"] }, reviewer: true, files: ["a.ts"] }),
      pr(2, { readyToMerge: true, checks: { state: "passed", failing: [] }, headRefOid: "h2" }),
      pr(3, { mergeable: "CONFLICTING", files: ["a.ts", "b.ts"] }),
      pr(4, { checks: { state: "pending", failing: [] }, mergeStateStatus: "BLOCKED" }),
      pr(5, { state: "MERGED", baseRefName: "b2" }),
      pr(6, { readyToMerge: true, involved: false, files: ["b.ts"] }),
    ],
    commented_pull_requests: () => [1],
    pr_verdicts: () => [
      { folder: cwd, number: 2, head: "h2", yes: true, reason: "small and green" },
      { folder: cwd, number: 1, head: "x", yes: false, reason: "no" },
    ],
  });
  // Set to show all, so #6, which does not concern the user, is listed too.
  const { onView, onPrs } = panel({ cwds: [cwd], project: { pr_visibility: { [cwd]: "all" } } });
  await screen.findByText("b2");
  await waitFor(() => expect(marks("b2")).toContain("Would merge by itself: small and green"));
  expect(prList()).toEqual(["[Change the same file]", "(Overlap in a.ts and 1 more file)", "b1", "b3", "b6", "[No overlap]", "b2", "b5", "b4"]);
  expect(marks("b2")).toEqual(["Ready to merge", "Would merge by itself: small and green"]);
  expect(marks("b5")).toEqual(["Merged"]);
  expect(marks("b1")).toEqual(["Checks failed"]);
  expect(marks("b3")).toEqual(["Has conflicts"]);
  expect(marks("b4")).toEqual(["Checks running"]);
  expect(status("b4")).toBe("Running checks");
  expect(prButton("b5").style.getPropertyValue("--depth")).toBe("1");
  expect(prButton("b2").getAttribute("style")).toBeNull();
  expect(prButton("b2").className).toBe("item pr");
  expect(prButton("b2").parentElement!.className).toBe("");
  expect(prButton("b5").parentElement!.className).toBe("");
  expect(prButton("b2").parentElement!.title).toBe("Title 2");
  expect(prButton("b2").textContent).toContain("#2");
  const [overlapping, rest] = [...document.querySelectorAll(".pr-list-heading")];
  expect([overlapping.textContent, rest.textContent]).toEqual(["Change the same file3", "No overlap3"]);
  // The rows the bar joins are inside its list, and the line's hover text holds every shared file.
  expect(document.querySelectorAll(".pr-overlap .item.pr")).toHaveLength(3);
  expect(screen.getByText("Overlap in a.ts and 1 more file").title).toBe("a.ts\nb.ts");
  // #6 is the sixth row and is listed with no button to reveal it.
  expect(screen.getByText("b6")).toBeTruthy();
  expect(screen.queryByText(/more…/)).toBeNull();
  expect(onPrs).toHaveBeenCalledWith(cwd, expect.arrayContaining([expect.objectContaining({ number: 6 })]));
  fireEvent.click(prButton("b2"));
  expect(onView).toHaveBeenCalledWith({ session: "p", pr: 2, cwd });
  expect(prCache.get(cwd)!.map((p) => p.number)).toEqual([1, 2, 3, 4, 5, 6]);
  expect(JSON.parse(localStorage.getItem("pullRequests")!)[cwd]).toHaveLength(6);
});

test("the open pull request is marked current; every row has one icon", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2)] });
  panel({ cwds: [cwd], view: { session: "p", pr: 2, cwd } });
  await findPrRow("b1");
  expect(prList()).toEqual(["[No overlap]", "b1", "b2"]);
  expect(prButton("b2").getAttribute("aria-current")).toBe("true");
  expect(prButton("b1").getAttribute("aria-current")).toBeNull();
  expect(prButton("b1").querySelectorAll(".mark")).toHaveLength(1);
  expect(screen.queryByText(/more…|Show all|Show fewer/)).toBeNull();
});

test("a blocked agent's dot and the project's count pulse; an agent that only asks keeps a steady dot", async () => {
  backend({ pull_requests: () => [] });
  panel({
    waiting: { questions: 2, prs: 0, blocked: true },
    workers: [worker(1, { agent_asking: true, agent_blocked: "Waiting for your answer" }), worker(2, { agent_blocked: "Stopped at its usage limit" }), worker(3)],
  });
  await settle();
  expect(document.querySelector(".waiting")!.className).toBe("waiting blocked");
  expect(screen.getByRole("img", { name: "Waiting for your answer" }).className).toBe("dot blocked");
  expect(screen.getByRole("img", { name: "Stopped at its usage limit" }).className).toBe("dot blocked");
  expect(document.querySelectorAll(".agent-row .dot")).toHaveLength(2);
});

test("an agent's robot keeps its number, and its tooltip adds the agent's name once it has one", async () => {
  backend({ pull_requests: () => [] });
  panel({ workers: [worker(1, { agent_number: 1, agent_name: "plucky-otter" }), worker(2, { agent_number: 2 })] });
  await settle();
  const named = screen.getByRole("img", { name: "Agent 1, plucky-otter" });
  expect(named.getAttribute("title")).toBe("Agent 1, plucky-otter");
  expect(named.querySelector(".agent-number")!.textContent).toBe("1");
  expect(screen.getByRole("img", { name: "Agent 2" }).getAttribute("title")).toBe("Agent 2");
});

test("a count of pull requests alone stays steady red", async () => {
  backend({ pull_requests: () => [] });
  panel({ waiting: { questions: 0, prs: 1, blocked: false } });
  await settle();
  expect(document.querySelector(".waiting")!.className).toBe("waiting");
});

test("a ready pull request loses its tick while an agent on it is mid-turn", async () => {
  backend({ pull_requests: () => [pr(1, { readyToMerge: true }), pr(2, { readyToMerge: true })] });
  panel({ workers: [worker(1, { branch: "b1", agent_working: true, state: "talking" }), worker(2, { branch: "b2", agent_working: false })] });
  await findPrRow("b1");
  expect(marks("b1")).not.toContain("Ready to merge");
  expect(marks("b2")).toContain("Ready to merge");
});

test("agents on a pull request's branch show their step under the row, an idle agent shows in the icon's hover text, and a wait for a working tree shows none", async () => {
  backend({
    pull_requests: () => [
      pr(1, { checks: { state: "passed", failing: [] } }),
      pr(2),
      pr(3),
      pr(4, { checks: { state: "pending", failing: [] } }),
      pr(5),
    ],
  });
  panel({
    workers: [
      worker(1, { branch: "b1", agent_working: true, step: "Running tests" }),
      worker(2, { branch: "b2", agent_working: true, text: "fix the thing" }),
      worker(3, { branch: "b3", agent_working: false, state: "checks" }),
      worker(4, { branch: "b4", agent_working: true }),
      worker(5, { branch: "b5", agent_working: true }),
      worker(6, { branch: "b5", agent_working: false }),
      worker(7, { branch: "b5", worker_pane: null, deklonk: 42, waiting: "all 4 are in use" }),
    ],
  });
  await findPrRow("b1");
  expect(marks("b1")).toEqual([OPEN]);
  expect(status("b1")).toBe("Running tests");
  expect(status("b2")).toBe("Working…");
  expect(marks("b3")).toEqual([OPEN]);
  expect(prButton("b3").querySelector("title")!.textContent).toBe(`${OPEN}\nIts agent is waiting`);
  expect(status("b3")).toBeNull();
  expect(marks("b4")).toEqual(["Checks running"]);
  expect(status("b4")).toBe("Working…");
  expect(marks("b5")).toEqual([OPEN, "Waiting for its code quality ticket #42"]);
  expect(status("b5")).toBe("Working…");
});

test("the status line under a pull request whose agent is compacting says Compacting…", async () => {
  backend({ pull_requests: () => [pr(1)] });
  panel({ workers: [worker(1, { branch: "b1", agent_working: true, agent_compacting: true, step: "Running tests" })] });
  await findPrRow("b1");
  expect(status("b1")).toBe("Compacting…");
});

test("the status line under a pull request with a working agent shows its number and opens its pane", async () => {
  backend({ pull_requests: () => [pr(1), pr(2, { checks: { state: "pending", failing: [] } })] });
  const { onWorker, onView } = panel({
    workers: [
      worker(7, { branch: "b1", agent_working: true, step: "Running tests", agent_number: 3, agent_name: "odd-yak" }),
      worker(8, { branch: "b1", agent_working: true, agent_number: 4 }),
    ],
  });
  await findPrRow("b1");
  const line = prButton("b1").closest("li")!.querySelector(".pr-status")!;
  expect(line.tagName).toBe("BUTTON");
  expect(line.querySelector(".pr-status-text")!.textContent).toBe("Agents are working on this");
  expect(line.querySelector("[aria-label='Agent 3, odd-yak']")!.getAttribute("title")).toBe("Agent 3, odd-yak");
  expect(line.querySelector("[aria-label='Agent 4']")).toBeNull();
  fireEvent.click(line);
  expect(onWorker).toHaveBeenCalledWith(7);
  expect(onView).not.toHaveBeenCalled();
  const checks = prButton("b2").closest("li")!.querySelector(".pr-status")!;
  expect(checks.tagName).toBe("DIV");
  expect(checks.querySelector("[aria-label]")).toBeNull();
});
