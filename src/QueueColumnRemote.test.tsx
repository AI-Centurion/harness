// A queue row's pull request on the phone: it opens in the middle pane, as on the Mac, not in the browser.
import { fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { QueueColumn } from "./queue";

vi.mock("./transport", async (original) => ({ ...(await original<typeof import("./transport")>()), isRemote: true }));

test("on the phone a pull request opens in the middle pane", () => {
  const onPr = vi.fn();
  const onOpen = vi.fn();
  const base = { id: 1, project_id: "p", state: "review", text: "T", images: [], clarify: [], name: null, description: "Merge me", pr_number: 9, pr_folder: "/repo", pr_url: "https://x/9", overlaps: [] };
  render(
    <QueueColumn
      {...({ items: [base], onPr, onOpen, projects: [], unread: new Set(), verdicts: [], width: 600, busy: { items: new Map(), project: false } } as any)}
    />,
  );
  fireEvent.click(screen.getByRole("button", { name: "T1 Merge me" }));
  expect(onPr).toHaveBeenCalledWith(9, "/repo");
  expect(onOpen).not.toHaveBeenCalled();
  expect(vi.mocked(invoke)).not.toHaveBeenCalledWith("open_url", expect.anything());
});
