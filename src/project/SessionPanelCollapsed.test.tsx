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
