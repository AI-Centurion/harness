import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { SettingsDialog } from "./settings";

// The Settings dialog as the phone opens it: the remote connection is set up on the Mac only.
vi.mock("./transport", async (original) => ({ ...(await original<typeof import("./transport")>()), isRemote: true }));

test("the phone's Settings has no Remote connection tab", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect(screen.getByRole("checkbox", { hidden: true, name: "Keep this Mac awake while Harness is open" })).toBeTruthy();
  expect(screen.queryByRole("tab", { hidden: true, name: "Remote connection" })).toBeNull();
  expect(screen.queryByRole("checkbox", { hidden: true, name: "Share Harness with the people you invite" })).toBeNull();
});
