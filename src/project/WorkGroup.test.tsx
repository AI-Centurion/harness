import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test } from "vitest";
import { backend, id, panel, pr, prList, worker } from "./SessionPanel.helpers";
import { setWorkView } from "./workView";

beforeEach(() => act(() => setWorkView(true)));
afterEach(() => act(() => setWorkView(false)));

// First: the rows are loaded once per module, and a failure lets the next panel try again.
test("a failure to load which rows are expanded shows as an alert", async () => {
  backend({
    get_expanded_work_rows: () => {
      throw "no database";
    },
  });
  panel();
  expect((await screen.findByRole("alert")).textContent).toBe("Could not load which rows are expanded: no database");
});

test("while the pull requests are still on their way, the agents are listed and the count holds them", async () => {
  backend({ pull_requests: () => new Promise(() => {}) });
  panel({ workers: [worker(1), worker(2)] });
  expect(await screen.findByText("Worker 1")).toBeTruthy();
  expect(screen.getByText("Worker 2")).toBeTruthy();
  // "Loading…" shows only until the folders' repositories are read, not until their pull requests come.
  await waitFor(() => expect(screen.queryByText("Loading…")).toBeNull());
  fireEvent.click(screen.getByRole("button", { name: "Work", expanded: true }));
  expect((await screen.findByRole("button", { name: /^Work/, expanded: false })).getAttribute("aria-label")).toBe("Work, 2 hidden");
});

test("Show all lists the pull requests I am not involved in", async () => {
  backend({ pull_requests: () => [pr(1), pr(2, { involved: false })] });
  panel();
  await screen.findByText("b1");
  expect(prList()).toEqual(["[No overlap]", "b1"]);
  fireEvent.click(screen.getByText("Show all"));
  expect(prList()).toEqual(["[No overlap]", "b1", "b2"]);
});

test.each(["files", "repo", "branch", "next", "none"])("grouped by %s, agents with no pull request come after the list, in a list of their own", async (grouping) => {
  localStorage.setItem(`${id}/prGrouping`, grouping);
  backend({ pull_requests: () => [pr(1)] });
  panel({ workers: [worker(1), worker(2, { state: "talking" })] });
  const list = (await screen.findByText("b1")).closest("ul")!;
  expect(list.nextElementSibling!.className).toBe("work-unlinked");
  expect([...list.nextElementSibling!.children]).toHaveLength(2);
});
