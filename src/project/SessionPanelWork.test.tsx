import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { backend, folder, panel, pr, worker } from "./SessionPanel.helpers";

const button = (name: string | RegExp) => screen.findByRole("button", { name });
const tree = () => folder("r-tree");

async function work(over: Parameters<typeof worker>[1] = {}) {
  backend({ pull_requests: () => [pr(1), pr(2)] });
  const p = panel({ workers: [worker(1, { branch: "b1", worktree: tree(), ...over }), worker(2)] });
  await screen.findByText(/b1/);
  return p;
}

test("a pull request with an agent has a button that shows and hides the agent under it, and one without has none", async () => {
  await work();
  const show = await button("Show the agents on #1");
  expect(screen.queryByRole("button", { name: /the agents on #2/ })).toBeNull();
  const agents = document.querySelector(".pr-agents")!;
  expect(agents.textContent).toContain("Worker 1");
  expect(agents.hasAttribute("inert")).toBe(true);
  fireEvent.click(show);
  const hide = await button("Hide the agents on #1");
  expect(agents.hasAttribute("inert")).toBe(false);
  fireEvent.click(hide);
  await button("Show the agents on #1");
  expect(agents.hasAttribute("inert")).toBe(true);
});

test("a click on a pull request opens it and leaves its agents hidden", async () => {
  const p = await work();
  fireEvent.click(screen.getByText(/b1/));
  expect(p.onView).toHaveBeenCalledWith(expect.objectContaining({ pr: 1, cwd: folder("r") }));
  expect(await button("Show the agents on #1")).toBeTruthy();
});

test("an agent's row opens the agent, and its tree icon shows its working tree", async () => {
  const p = await work();
  fireEvent.click(await button("Show the working tree of Worker 1"));
  await button("Hide the working tree of Worker 1");
  expect(p.onWorker).not.toHaveBeenCalled();
  const shown = document.querySelector(".pr-agents .agent-tree")!;
  expect(shown.getAttribute("data-open")).toBe("true");
  expect(shown.querySelector(".item.tree")!.getAttribute("title")).toBe(tree());
  fireEvent.click(document.querySelector(".pr-agents .agent-row .line")!);
  expect(p.onWorker).toHaveBeenCalledWith(1);
  expect(screen.queryByRole("button", { name: /the working tree of Worker 2/ })).toBeNull();
});

test("an agent with no pull request is listed below them", async () => {
  await work();
  await waitFor(() => expect(document.querySelector(".work-unlinked")!.textContent).toContain("Worker 2"));
  expect(document.querySelector(".work-unlinked")!.textContent).not.toContain("Worker 1");
});

test("the button's icon has a dot while its agent waits for an answer", async () => {
  await work({ agent_asking: true });
  expect((await button("Show the agents on #1")).querySelectorAll(".dot")).toHaveLength(1);
});

test("an agent's working tree lists its files, opens folders in place, and says when a folder is empty or unreadable", async () => {
  const feature = folder("feature");
  backend({
    browse_files: ({ dir }) => {
      if (dir === feature) return [{ name: "docs", path: `${dir}/docs`, dir: true }, { name: "locked", path: `${dir}/locked`, dir: true }];
      if (dir.endsWith("locked")) throw "Permission denied";
      return [];
    },
  });
  panel({ workers: [worker(1, { worktree: feature })] });
  fireEvent.click(await button("Show the working tree of Worker 1"));
  fireEvent.click(await button("Show the files in feature"));
  const docs = (await screen.findByText("docs")).closest("button")!;
  expect(docs.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(docs);
  expect(docs.getAttribute("aria-expanded")).toBe("true");
  expect(await screen.findByText("Nothing to show in this folder.")).toBeTruthy();
  fireEvent.click(screen.getByText("locked"));
  expect(await screen.findByText("Permission denied")).toBeTruthy();
  fireEvent.click(docs);
  expect(screen.queryByText("Nothing to show in this folder.")).toBeNull();
});
