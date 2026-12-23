// Settings → Remote connection → Tasks on GitHub: setting up the GitHub App and removing it.
import { invoke } from "@tauri-apps/api/core";
import { fireEvent, render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { GitHubAppSetting } from "./GitHubAppSetting";

test("saves the App's id and the text of its key file, then removes it", async () => {
  vi.mocked(invoke).mockResolvedValue(null);
  render(<GitHubAppSetting />);
  const save = await screen.findByRole<HTMLButtonElement>("button", { name: "Save" });
  fireEvent.change(screen.getByLabelText("App ID"), { target: { value: " 123456 " } });
  expect(save.disabled).toBe(true);
  const file = Object.assign(new File([], "app.pem"), { text: async () => "PEM" });
  fireEvent.change(screen.getByLabelText("Private key file (.pem)"), { target: { files: [file] } });
  fireEvent.click(save);
  fireEvent.click(await screen.findByRole("button", { name: "Remove" }));
  expect(await screen.findByLabelText("App ID")).toBeTruthy();
  expect(vi.mocked(invoke).mock.calls.slice(1)).toEqual([["save_github_app", { appId: "123456", privateKey: "PEM" }], ["remove_github_app"]]);
});
