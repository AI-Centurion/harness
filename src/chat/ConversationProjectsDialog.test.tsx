import { fireEvent, render, renderHook, screen, waitFor, within } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { SLACK_THREADS } from "../mock/slack";
import { stubDialogElement } from "../test/dialogElement";
import { useSlackTabs } from "../slack/SlackTabs";
import { ConversationProjectsDialog } from "./ConversationProjectsDialog";

const [BILLING_THREAD] = SLACK_THREADS;
const PROJECTS = [
  { id: "old", name: "Old experiments", archived: true },
  { id: "api", name: "Billing API", archived: false },
  { id: "site", name: "Site", archived: false },
];

beforeEach(stubDialogElement);

test("the Slack projects dialog lists archived projects after the active ones, labelled, and saves a ticked one", async () => {
  const onSave = vi.fn(async () => {});
  render(<ConversationProjectsDialog name="billing" start={BILLING_THREAD.projects} projects={PROJECTS} onSave={onSave} onClose={() => {}} />);
  const dialog = screen.getByRole("dialog", { name: "Projects in billing" });
  expect(within(dialog).getAllByRole("listitem").map((li) => li.textContent?.trim())).toEqual(["Billing API", "Site", "Old experimentsArchived"]);
  fireEvent.click(within(dialog).getByRole("checkbox", { name: /Old experiments/ }));
  fireEvent.click(within(dialog).getByRole("button", { name: "Save" }));
  await waitFor(() => expect(onSave).toHaveBeenCalledWith(["api", "old"]));
});

test("unticking a project saves the rest, and a failed save shows its error and lets the user try again", async () => {
  const onSave = vi.fn(async () => {
    throw new Error("disk full");
  });
  render(<ConversationProjectsDialog name="billing" start={["api", "site"]} projects={PROJECTS} onSave={onSave} onClose={() => {}} />);
  const dialog = screen.getByRole("dialog", { name: "Projects in billing" });
  fireEvent.click(within(dialog).getByRole("checkbox", { name: "Billing API" }));
  const save = within(dialog).getByRole("button", { name: "Save" }) as HTMLButtonElement;
  fireEvent.click(save);
  expect(await within(dialog).findByText("Error: disk full")).toBeTruthy();
  expect(onSave).toHaveBeenCalledWith(["site"]);
  expect(save.disabled).toBe(false);
  expect((dialog as HTMLDialogElement).open).toBe(true);
});

test("Cancel closes the Slack projects dialog without saving, and an empty list says there are no projects", () => {
  const onSave = vi.fn(async () => {});
  const onClose = vi.fn();
  render(<ConversationProjectsDialog name="billing" start={BILLING_THREAD.projects} projects={[]} onSave={onSave} onClose={onClose} />);
  const dialog = screen.getByRole("dialog", { name: "Projects in billing" });
  expect(within(dialog).getAllByRole("listitem").map((li) => li.textContent)).toEqual(["No projects yet."]);
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  expect(onClose).toHaveBeenCalledTimes(1);
  expect(onSave).not.toHaveBeenCalled();
});

test("a Slack tab names an archived project it is about", () => {
  const thread = { ...BILLING_THREAD, projects: ["old", "api"] };
  const none = new Set<number>();
  const { result } = renderHook(() => useSlackTabs({ threads: [thread], waiting: none, asking: none, finished: none, current: thread, projects: PROJECTS, onPick: vi.fn(), onEnd: vi.fn(), onProjects: vi.fn(async () => {}) }));
  render(<>{result.current.tabs[0].tab}</>);
  expect(screen.getByRole("button", { name: "Chat context: Old experiments, Billing API" })).toBeTruthy();
});
