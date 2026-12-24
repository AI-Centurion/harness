import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, calls, folder, id, pr, panel, prList, prButton, settle } from "./SessionPanel.helpers";

test("every involved pull request is listed with no more… button; Show all adds the others and Show fewer hides them", async () => {
  backend({
    pull_requests: () => [1, 2, 3, 4, 5, 6, 7, 8, 9].map((i) => pr(i, { involved: i <= 7, checks: { state: "passed", failing: [] } })),
  });
  panel();
  await screen.findByText("#1 b1");
  expect(prList()).toHaveLength(8);
  expect(screen.queryByText(/more…/)).toBeNull();
  expect(screen.queryByText("#8 b8")).toBeNull();
  const all = screen.getByText("Show all").closest("button")!;
  expect(all.getAttribute("aria-expanded")).toBe("false");
  expect(all.querySelector("span.mark")).toBeTruthy();
  fireEvent.click(all);
  expect(prList()).toHaveLength(10);
  expect(screen.getByText("#9 b9")).toBeTruthy();
  const fewer = screen.getByText("Show fewer").closest("button")!;
  expect(fewer.getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(fewer);
  expect(prList()).toHaveLength(8);
  expect(screen.queryByText("#8 b8")).toBeNull();
});

test("a repository set to show all lists all its pull requests with no button", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [1, 2, 3, 4, 5, 6, 7].map((i) => pr(i, { involved: false })) });
  panel({ cwds: [cwd], project: { pr_visibility: { [cwd]: "all" } } });
  await screen.findByText("#1 b1");
  expect(screen.getByText("#7 b7")).toBeTruthy();
  expect(screen.queryByText(/more…|Show all|Show fewer/)).toBeNull();
});

test("with only my pull requests on, the others come after Show all", async () => {
  const cwd = folder("r");
  const wt = folder("wt");
  backend({
    git_repo: () => ({ worktrees: [{ path: wt, branch: "b5" }], branches: [] }),
    pull_requests: () => [
      pr(1),
      pr(2, { involved: false }),
      pr(3, { involved: false, dependabot: true }),
      pr(4, { involved: false }),
      pr(5, { involved: false }),
      pr(6, { involved: false }),
    ],
    commented_pull_requests: () => [4],
  });
  panel({ cwds: [cwd], view: { session: "p", pr: 6, cwd } });
  await screen.findByText("#4 b4");
  // #3 is Dependabot's, which counts only with the project's switch on; #6 is the open one.
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#6 b6"]);
  expect(prButton("#6 b6").className).toBe("item pr");
  expect(prButton("#4 b4").className).toBe("item pr relevant");
  const all = screen.getByText("Show all").closest("button")!;
  expect(all.querySelector("span.mark")).toBeNull();
  fireEvent.click(all);
  // The open #6 sits among the others, where it stays when another pull request is opened.
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#2 b2", "#3 b3", "#6 b6"]);
  expect(screen.queryByText("Show all")).toBeNull();
  fireEvent.click(screen.getByText("Show fewer"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#4 b4", "#5 b5", "#6 b6"]);
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("opening a pull request that Show fewer would hide keeps the Show fewer button", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2, { involved: false })] });
  const r = panel({ cwds: [cwd] });
  await screen.findByText("#1 b1");
  fireEvent.click(screen.getByText("Show all"));
  r.rerender({ session: "p", pr: 2, cwd });
  expect(screen.getByText("Show fewer")).toBeTruthy();
  fireEvent.click(screen.getByText("Show fewer"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2"]);
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("a pull request another project's queue item is on is left out, unless it is the open one", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1), pr(2), pr(3)] });
  const r = panel({ cwds: [cwd], prHere: (c, p) => c === cwd && p.number === 1 });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1"]);
  r.rerender({ session: "p", pr: 2, cwd });
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2"]);
});

test("Dependabot's pull requests count as mine with the project's switch on", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1, { involved: false, dependabot: true }), pr(2, { involved: false })] });
  panel({ cwds: [cwd], project: { dependabot_overrides: { [cwd]: true } } });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1"]);
});

test("Show all stays until the panel closes", async () => {
  backend({ pull_requests: () => [1, 2, 3, 4, 5, 6, 7].map((i) => pr(i, { involved: i < 7 })) });
  const r = panel();
  await screen.findByText("#1 b1");
  fireEvent.click(screen.getByText("Show all"));
  expect(screen.getByText("#7 b7")).toBeTruthy();
  // Folding the project closes the panel, which folds the list back.
  fireEvent.click(r.container.querySelector("button.name")!);
  fireEvent.click(r.container.querySelector("button.name")!);
  await settle();
  expect(screen.queryByText("#7 b7")).toBeNull();
  expect(screen.getByText("Show all")).toBeTruthy();
});

test("a closed panel fetches nothing", async () => {
  panel({ selected: false });
  await settle();
  expect(calls("pull_requests")).toEqual([]);
  expect(calls("git_repo")).toEqual([]);
});

test("a repository set to show none lists none of its pull requests; the others keep their own choice", async () => {
  const [hidden, shown] = [folder("h"), folder("s")];
  backend({ pull_requests: ({ cwd }: { cwd: string }) => (cwd === hidden ? [pr(1), pr(2, { involved: false })] : [pr(3), pr(4, { involved: false })]) });
  panel({ cwds: [hidden, shown], project: { pr_visibility: { [hidden]: "none" } } });
  await screen.findByText(/#3 b3/);
  expect(screen.queryByText(/#1 b1/)).toBeNull();
  expect(screen.queryByText(/#4 b4/)).toBeNull();
  fireEvent.click(screen.getByText("Show all"));
  expect(screen.getByText(/#4 b4/)).toBeTruthy();
  expect(screen.queryByText(/#2 b2/)).toBeNull();
});

test("a pull request another project's agent opened comes after Show all unless I review it or have its branch here", async () => {
  const cwd = folder("r");
  backend({
    git_repo: () => ({ worktrees: [{ path: folder("wt"), branch: "b4" }], branches: [] }),
    pull_requests: () => [pr(1, { agentProject: id }), pr(2, { agentProject: "other" }), pr(3, { agentProject: "other", reviewer: true }), pr(4, { agentProject: "other" })],
  });
  panel({ cwds: [cwd] });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#3 b3", "#4 b4"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#3 b3", "#4 b4", "#2 b2"]);
});

test("a pull request an agent opened as a bot account is listed in the agent's project only, and one no agent opened stays hidden", async () => {
  const cwd = folder("r");
  backend({ pull_requests: () => [pr(1, { involved: false, agentProject: id }), pr(2, { involved: false, agentProject: "other" }), pr(3, { involved: false })] });
  panel({ cwds: [cwd] });
  await screen.findByText("#1 b1");
  expect(prList()).toEqual(["[No shared files]", "#1 b1"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[No shared files]", "#1 b1", "#2 b2", "#3 b3"]);
});
