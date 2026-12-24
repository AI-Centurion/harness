import { act, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { SettingsDialog } from "./settings";

// The Settings dialog as the phone opens it: the relay is set up on the Mac only.
vi.mock("./transport", async (original) => ({ ...(await original<typeof import("./transport")>()), isRemote: true }));

test("the phone's Settings has no Remote work page", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  vi.mocked(invoke).mockImplementation(() => new Promise(() => {}));
  render(<SettingsDialog onClose={() => {}} onSaved={() => {}} />);
  await act(async () => {});
  expect(screen.getByRole("switch", { hidden: true, name: "Keep the Mac awake" })).toBeTruthy();
  expect(screen.queryByRole("tab", { hidden: true, name: "Remote work" })).toBeNull();
  expect(screen.queryByRole("switch", { hidden: true, name: "Remote Harness sharing" })).toBeNull();
});
