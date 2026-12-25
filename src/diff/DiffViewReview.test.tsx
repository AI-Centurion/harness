import { act, fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { handlers, backend, calls, fail, later, prd, worker, on, view, button } from "./DiffView.helpers";

const openReview = async () => fireEvent.click(await screen.findByRole("button", { name: "Review ▾" }));
const reviewItem = (name: string) => screen.getByRole("menuitem", { name });

test.each([
  [{ reviewRequested: true, mine: true }, "LGTM", "approve_pull_request"],
  [{ reviewRequested: false, mine: false }, "Add me as reviewer and LGTM", "add_reviewer_and_approve"],
])("approving %o", async (over, label, cmd) => {
  const done = later();
  backend({ pull_request_diff: () => prd(over), [cmd]: () => done.promise });
  view();
  await openReview();
  fireEvent.click(reviewItem(label));
  expect((button("Approving…") as HTMLButtonElement).disabled).toBe(true);
  expect(calls(cmd)).toEqual([{ cwd: "/src/widgets", number: 5 }]);
  await act(async () => done.resolve(null));
  expect(screen.getByText("Approved")).toBeTruthy();
  expect(button("Request changes")).toBeTruthy();
});

test("a failed approval shows why and offers it again; my own unrequested pull request offers none", async () => {
  backend({ pull_request_diff: () => prd({ reviewRequested: true }), approve_pull_request: fail("own pull request") });
  const { unmount } = view();
  await openReview();
  fireEvent.click(reviewItem("LGTM"));
  expect(await screen.findByText("own pull request")).toBeTruthy();
  await openReview();
  expect((reviewItem("LGTM") as HTMLButtonElement).disabled).toBe(false);
  unmount();
  backend();
  view();
  await screen.findByRole("button", { name: "Merge" });
  expect(screen.queryByRole("button", { name: "Review ▾" })).toBeNull();
});

test("Open on GitHub shows a failure and clears it on success", async () => {
  backend({ open_pull_request: fail("no browser") });
  const { container } = view();
  fireEvent.click(await screen.findByRole("button", { name: "Open on GitHub" }));
  expect(await screen.findByText("no browser")).toBeTruthy();
  handlers.open_pull_request = () => null;
  fireEvent.click(button("Open on GitHub"));
  await waitFor(() => expect(container.querySelector(".error")).toBeNull());
  expect(calls("open_pull_request")).toEqual([{ cwd: "/src/widgets", number: 5 }, { cwd: "/src/widgets", number: 5 }]);
});

test("Request changes adds a change item, and closing the dialog puts the focus back", async () => {
  backend({ add_finishing_item: () => "added" });
  view();
  fireEvent.click(await screen.findByRole("button", { name: "Request changes" }));
  expect(screen.getByText("What should change in pull request #5?")).toBeTruthy();
  expect(screen.getByText("Added to the front of the project's queue.")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Rename it." } });
  fireEvent.click(button("Send"));
  await waitFor(() => expect(on.onSent).toHaveBeenCalledTimes(1));
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "change", number: 5, title: "Add things", branch: "feat-x", note: "Rename it." }]);
  expect(screen.queryByText("What should change in pull request #5?")).toBeNull();
  expect(document.activeElement).toBe(button("Request changes"));
  expect(localStorage.length === 0 || !JSON.stringify({ ...localStorage }).includes("Rename it.")).toBe(true);
});

test("Request changes in the Review menu shuts the menu, and closing the dialog puts the focus on Review", async () => {
  backend({ pull_request_diff: () => prd({ mine: false }) });
  view();
  await openReview();
  fireEvent.click(reviewItem("Request changes"));
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.click(button("Cancel"));
  expect(screen.queryByText("What should change in pull request #5?")).toBeNull();
  expect(document.activeElement).toBe(button("Review ▾"));
});

test("Request changes goes to the worker kept on the pull request", async () => {
  backend({ send_to_pane: () => null });
  view({ workers: [worker(5, { state: "checks" })] });
  fireEvent.click(await screen.findByRole("button", { name: "Request changes" }));
  expect(screen.getByText("Sent to the agent working on this pull request.")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Rename it." } });
  fireEvent.click(button("Send"));
  await waitFor(() => expect(on.onSent).toHaveBeenCalledTimes(1));
  expect(calls("send_to_pane")).toEqual([{ pane: "%5", text: "In pull request #5 (Add things, branch feat-x): Rename it." }]);
});

test("shows each worker on the branch, and its name opens the worker's log", async () => {
  view({
    workers: [
      worker(3, { description: "Fix it", step: "Running tests", agent_working: true }),
      worker(4, { state: "checks", text: "Second\nmore", agent_number: 2, agent_name: "odd-yak", agent_on_github: true }),
      worker(6, { branch: "other" }),
    ],
  });
  await screen.findByRole("button", { name: "Merge" });
  const rows = [...document.querySelectorAll(".busy-row")];
  expect(rows.map((r) => r.textContent)).toEqual([" AgentRunning tests", " Agent 2, odd-yak on GitHub⏳waiting"]);
  expect(rows.map((r) => !!r.querySelector(".spinner"))).toEqual([true, false]);
  const logs = screen.getAllByRole("button", { name: /^Open the log of Agent/ });
  expect(logs.map((b) => b.title)).toEqual(["Fix it", "Second"]);
  fireEvent.click(logs[1]);
  expect(on.onWorker).toHaveBeenCalledWith(4);
});

test("says that a waiting agent waits, not its last step", async () => {
  view({ workers: [worker(4, { state: "checks", step: "Running git fetch", agent_working: false })] });
  await screen.findByRole("button", { name: "Merge" });
  const row = document.querySelector(".busy-row")!;
  expect(row.textContent).toBe(" Agent⏳waiting");
  expect(screen.queryByText("Running git fetch")).toBeNull();
});
