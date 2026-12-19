// Settings → Backups on the phone: it says backups are set up on the Mac, and asks the Mac nothing.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { BackupSetting } from "./BackupSetting";

vi.mock("../transport", async (original) => ({
  ...(await original<typeof import("../transport")>()),
  isRemote: true,
}));

test("on the phone the Backups tab points to the Mac and never asks for the key", () => {
  render(<BackupSetting />);
  expect(
    screen.getByText("Backups are set up in Harness on your Mac."),
  ).toBeTruthy();
  expect(vi.mocked(invoke)).not.toHaveBeenCalled();
});
