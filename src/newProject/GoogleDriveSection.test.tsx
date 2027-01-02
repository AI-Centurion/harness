// The Google Drive part of the new project page.
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { afterEach, expect, test, vi } from "vitest";
import type { ContextProgress, ContextToAdd } from "../dialogs";
import { googleAnswers } from "../mock/google";
import { GoogleDriveSection } from "./GoogleDriveSection";
import { useAdding } from "./useAdding";

afterEach(cleanup);

const BRIEF = { kind: "drive", value: "brief", driveItem: { name: "Recipe app brief", kind: "doc" } };

async function open(more: Record<string, (a: Record<string, unknown>) => unknown> = {}) {
  const answers: Record<string, (a: Record<string, unknown>) => unknown> = { ...googleAnswers(() => true), ...more };
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => answers[cmd]?.(args as Record<string, unknown>)) as typeof invoke);
  const onAdd = vi.fn(async (items: ContextToAdd[], onProgress: ContextProgress) => items.forEach((_, i) => onProgress(i, null)));
  const Section = () => <GoogleDriveSection adding={useAdding(onAdd)} />;
  render(<Section />);
  await screen.findByRole("heading", { name: "Google Drive" });
  await act(async () => {});
  return onAdd;
}
const type = (field: string, value: string) => fireEvent.change(screen.getByLabelText(field), { target: { value } });

test("the files opened last are listed, and Add adds one without a Dependabot choice", async () => {
  const onAdd = await open();
  const recent = await screen.findByRole("region", { name: "Recently opened" });
  const rows = await within(recent).findAllByRole("listitem");
  expect(rows).toHaveLength(5);
  expect(rows[2].textContent).toContain("shared drive · opened 2 days ago");
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Add Recipe app brief" })));
  expect(onAdd.mock.calls[0][0]).toEqual([BRIEF]);
  expect(screen.getByRole("button", { name: "✓ Added Recipe app brief" })).toBeTruthy();
});

test("a search lists what matches, or says nothing does, or why it failed", async () => {
  await open();
  type("Search Google Drive", "launch");
  const matching = await screen.findByRole("region", { name: "Matching files" });
  await waitFor(() => expect(within(matching).getAllByRole("listitem")).toHaveLength(4));
  type("Search Google Drive", "zebra");
  await screen.findByText("Nothing in your Drive matches.");
  cleanup();
  await open({ recent_drive_items: () => Promise.reject("No internet.") });
  await screen.findByText("No internet.");
});

test("a link adds the file it leads to, and anything else says it is no link", async () => {
  const onAdd = await open();
  const addLink = async (link: string) => {
    type("Link to a doc or folder", link);
    await act(async () => void fireEvent.submit(screen.getByLabelText("Link to a doc or folder").closest("form")!));
  };
  await addLink("the brief");
  expect(screen.getByRole("alert").textContent).toBe("That is not a link to a Google Drive file or folder.");
  expect(onAdd).not.toHaveBeenCalled();
  await addLink("https://drive.google.com/open?id=brief");
  expect(onAdd.mock.calls[0][0]).toEqual([BRIEF]);
  expect(screen.queryByRole("alert")).toBeNull();
});

test("while Google is not connected, Connect signs in and then lists the files", async () => {
  await open({ google_status: () => ({ email: null }) });
  expect(screen.queryByLabelText("Search Google Drive")).toBeNull();
  await act(async () => void fireEvent.click(screen.getByRole("button", { name: "Connect" })));
  expect(await screen.findByRole("region", { name: "Recently opened" })).toBeTruthy();
});
