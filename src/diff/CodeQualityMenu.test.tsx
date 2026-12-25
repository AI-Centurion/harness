import { fireEvent, screen, waitFor } from "@testing-library/react";
import { expect, test } from "vitest";
import { CODE_QUALITY, QUEUE_LINK_EVENT } from "../util";
import { qualityStatus } from "../mock/codeQuality";
import { backend, calls, fail, view } from "./DiffView.helpers";

const menu = async () => fireEvent.click(await screen.findByRole("button", { name: "Code quality ▾" }));
const step = (name: RegExp) => screen.getByRole("menuitem", { name }) as HTMLButtonElement;

test("Code quality lists its five steps, a pressed one ticked and off, and a press adds that step's item", async () => {
  backend({ code_quality_status: () => qualityStatus(["tests"]), add_finishing_item: () => "added" });
  view();
  await menu();
  expect(screen.getAllByRole("menuitem").map((b) => b.textContent)).toEqual(["Add unit test coverage✓", "Split large files", "Run mutation testing", "Run clean code", "Run all"]);
  expect(step(/Add unit test coverage/).disabled).toBe(true);
  fireEvent.click(step(/Run clean code/));
  expect(await screen.findByText("Started: Run clean code.")).toBeTruthy();
  expect(calls("add_finishing_item")).toEqual([{ cwd: "/src/widgets", kind: "clean", number: 5, title: "Add things", branch: "feat-x", note: "", manual: true }]);
  // The menu shuts and the status is read again, so the new item turns every step off.
  expect(screen.queryByRole("menu")).toBeNull();
  await waitFor(() => expect(calls("code_quality_status")).toHaveLength(2));
});

test("while a code-quality item is live every step is off and Open links to it", async () => {
  backend({ code_quality_status: () => ({ ...qualityStatus([]), live: 31, steps: qualityStatus([]).steps.map((s) => ({ ...s, enabled: false })) }) });
  view();
  await menu();
  expect(screen.getAllByRole("menuitem").every((b) => (b as HTMLButtonElement).disabled)).toBe(true);
  const opened: string[] = [];
  const onOpen = (e: Event) => opened.push((e as CustomEvent<string>).detail);
  addEventListener(QUEUE_LINK_EVENT, onOpen);
  fireEvent.click(screen.getByRole("button", { name: "Open #31" }));
  removeEventListener(QUEUE_LINK_EVENT, onOpen);
  expect(opened).toEqual(["https://harness.invalid/queue/31"]);
  // Escape shuts the menu.
  fireEvent.keyDown(document, { key: "Escape" });
  expect(screen.queryByRole("menu")).toBeNull();
});

test("a step the menu has no label for shows its kind", async () => {
  backend({ code_quality_status: () => ({ ...qualityStatus([]), steps: [{ step: "fuzz", ticked: false, enabled: true }] }), add_finishing_item: () => "added" });
  view();
  await menu();
  fireEvent.click(step(/^fuzz$/));
  expect(await screen.findByText("Started: fuzz.")).toBeTruthy();
});

test("a step handed to the agent on the branch says so", async () => {
  backend({ code_quality_status: () => ({ ...qualityStatus([]), steps: [{ step: "fuzz", ticked: false, enabled: true }] }), add_finishing_item: () => "joined" });
  view();
  await menu();
  fireEvent.click(step(/^fuzz$/));
  expect(await screen.findByText("Sent to the agent working on its branch: fuzz.")).toBeTruthy();
});

test("Code quality says when an item exists already, and shows a failure", async () => {
  backend({ code_quality_status: () => qualityStatus([]), add_finishing_item: () => "skipped" });
  const { unmount } = view();
  await menu();
  fireEvent.click(step(/Run all/));
  expect(await screen.findByText("A code quality item is already working on this pull request.")).toBeTruthy();
  unmount();
  backend({ code_quality_status: () => qualityStatus([]), add_finishing_item: fail("queue is locked") });
  view();
  await menu();
  fireEvent.click(step(/Run all/));
  expect(await screen.findByText("queue is locked")).toBeTruthy();
});

test("no Code quality menu for a pull request whose ticket was made in Production, and a status failure shows", async () => {
  backend({ code_quality_status: () => ({ ...qualityStatus([]), production: true }) });
  const { unmount } = view();
  await screen.findByRole("button", { name: "Merge" });
  await waitFor(() => expect(calls("code_quality_status")).toHaveLength(1));
  expect(screen.queryByRole("button", { name: "Code quality ▾" })).toBeNull();
  unmount();
  backend({ code_quality_status: fail("gh: not found") });
  view();
  expect(await screen.findByText("Code quality: gh: not found")).toBeTruthy();
});

test("the mock's steps are the menu's", () => {
  expect(qualityStatus([]).steps.map((s) => s.step)).toEqual(CODE_QUALITY);
});

test("what a press sent is read out as a status", async () => {
  backend({ code_quality_status: () => qualityStatus([]), add_finishing_item: () => "added" });
  view();
  await menu();
  fireEvent.click(step(/Run clean code/));
  const sent = await screen.findByText("Started: Run clean code.");
  expect(sent.getAttribute("role")).toBe("status");
  expect(sent.className).toBe("muted");
});
