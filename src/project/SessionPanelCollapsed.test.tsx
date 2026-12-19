import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, folder, pr, worker, panel, heading, settle } from "./SessionPanel.helpers";

test("collapsed groups give their counts and dots", async () => {
  const cwd = folder("r");
  backend({
    git_repo: () => ({ worktrees: [{ path: `${cwd}`, branch: "main" }], branches: [{ name: "main" }, { name: "b1" }, { name: "loose" }] }),
    pull_requests: () => [pr(1, { readyToMerge: true }), pr(2)],
    markdown_files: () => [{ label: "README.md", path: `${cwd}/README.md` }],
  });
  panel({
    cwds: [cwd],
    workers: [worker(1), worker(2, { agent_asking: true })],
    project: { project_contexts: [{ path: "/ctx", tmux_session: null }], files: ["/elsewhere/x.md"] },
  });
  await screen.findByText("#1 b1");
  await screen.findByText("README.md");
  for (const g of ["Pull requests", "Agents", "Project context", "Important files", "Artifacts", "Branches", "Working trees"]) {
    fireEvent.click(heading(g));
  }
  const shut = async (name: RegExp) => (await screen.findByRole("button", { name, expanded: false })).getAttribute("aria-label");
  expect(await shut(/^Pull requests/)).toBe("Pull requests, 2 hidden, something here is waiting for you");
  expect(await shut(/^Agents/)).toBe("Agents, 2 hidden, something here is waiting for you");
  expect(await shut(/^Project context/)).toBe("Project context, 1 hidden");
  expect(await shut(/^Important files/)).toBe("Important files, 2 hidden");
  expect(await shut(/^Artifacts/)).toBe("Artifacts");
  expect(await shut(/^Branches/)).toBe("Branches, 2 hidden");
  expect(await shut(/^Working trees/)).toBe("Working trees, 1 hidden");
});

test("collapsed Agents shows an unread worker's blue dot, and nothing when there is none", async () => {
  const first = panel({ workers: [worker(1), worker(2)], unread: new Set(["w\n2"]) });
  await settle();
  fireEvent.click(heading("Agents"));
  expect((await screen.findByRole("button", { name: /^Agents/, expanded: false })).getAttribute("aria-label")).toBe(
    "Agents, 2 hidden, something here changed",
  );
  first.unmount();
  panel({ workers: [worker(1)] });
  await settle();
  expect((await screen.findByRole("button", { name: /^Agents/, expanded: false })).getAttribute("aria-label")).toBe("Agents, 1 hidden");
});

test("counts wait for every folder to answer", async () => {
  const [a, b] = [folder("alpha"), folder("beta")];
  backend({
    git_repo: ({ cwd }) => (cwd === a ? { worktrees: [], branches: [{ name: "x" }] } : new Promise(() => {})),
    markdown_files: ({ cwd }) => (cwd === a ? [] : new Promise(() => {})),
  });
  panel({ cwds: [a, b] });
  await settle();
  for (const g of ["Important files", "Branches", "Working trees"]) fireEvent.click(heading(g));
  expect((await screen.findByRole("button", { name: /^Branches/, expanded: false })).getAttribute("aria-label")).toBe("Branches");
  expect(screen.getByRole("button", { name: /^Working trees/, expanded: false }).getAttribute("aria-label")).toBe("Working trees");
  expect(screen.getByRole("button", { name: /^Important files/, expanded: false }).getAttribute("aria-label")).toBe("Important files");
});

test("collapsed Agents puts each agent and its held tree under its pull request's row", async () => {
  const cwd = folder("r");
  const chatTree = folder("chat");
  backend({
    git_repo: () => ({ worktrees: [{ path: cwd, branch: "main" }, { path: chatTree, branch: "b2" }], branches: [] }),
    pull_requests: () => [pr(1), pr(2), pr(3)],
  });
  const workers = [
    worker(1, { pr_number: 1, pr_folder: cwd, branch: "b1", agent_working: true, step: "Running git status" }),
    worker(2, { state: "talking", worktree: chatTree, agent_working: true }),
    worker(3, { agent_asking: true }),
    // Waiting, so it stays under Agents though it has a pull request.
    worker(4, { pr_number: 3, pr_folder: cwd }),
  ];
  panel({ cwds: [cwd], workers });
  await screen.findByText("#1 b1");
  // The agents' list right after a pull request's row, if any.
  const underPr = (label: string) => {
    const next = screen.getByText(label).closest("li")!.nextElementSibling;
    return next?.classList.contains("pr-agents") ? next : null;
  };
  expect(document.querySelector(".pr-agents")).toBeNull();
  expect(document.querySelector(".pr-status")).not.toBeNull();
  fireEvent.click(heading("Working trees"));
  fireEvent.click(heading("Agents"));
  await screen.findByRole("button", { name: /^Agents/, expanded: false });
  expect(underPr("#1 b1")!.textContent).toContain("Worker 1");
  expect(document.querySelector(".pr-status")).toBeNull();
  const second = underPr("#2 b2")!;
  expect(second.textContent).toContain("b2"); // a conversation on a pull request shows its branch
  expect(second.querySelector(".nested-tree")!.getAttribute("title")).toBe(chatTree);
  expect(underPr("#3 b3")).toBeNull();
  expect(screen.queryByText("Worker 3")).toBeNull();
  expect(screen.queryByText("Worker 4")).toBeNull();
  // The heading counts every agent, including those under a pull request row.
  expect(screen.getByRole("button", { name: /^Agents/, expanded: false }).getAttribute("aria-label")).toBe("Agents, 4 hidden, something here is waiting for you");
  // With Pull requests collapsed too, no row is there to go to: every agent stays under Agents.
  fireEvent.click(heading("Pull requests"));
  expect(await screen.findByRole("button", { name: "Agents, 4 hidden, something here is waiting for you", expanded: false })).toBeTruthy();
  expect(document.querySelector(".pr-agents")).toBeNull();
});
