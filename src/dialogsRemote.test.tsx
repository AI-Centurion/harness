// The Add project context dialog on the phone: its Folder tab has no Choose folder… button, since the folder picker
// would open on the Mac.
import { render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { AddContextsDialog } from "./dialogs";

vi.mock("./transport", async (original) => ({ ...(await original<typeof import("./transport")>()), isRemote: true }));

test("on the phone the Folder tab lists the folders but offers no Choose folder…", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  vi.mocked(invoke).mockImplementation((async (cmd: string) =>
    cmd === "folder_options" ? { location: "/src", folders: [{ name: "a", path: "/src/a" }] } : undefined) as typeof invoke);
  render(<AddContextsDialog projectContexts={[]} tab="folder" onAdd={vi.fn()} onClose={vi.fn()} />);
  expect(await screen.findByRole("option", { name: "a" })).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Choose folder…" })).toBeNull();
});
