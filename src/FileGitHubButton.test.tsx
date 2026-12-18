// The file viewer's GitHub button, with Tauri's back end mocked.
import { fireEvent, render, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { FileGitHubButton } from "./FileGitHubButton";

const URL = "https://github.com/acme/widgets/blob/main/README.md";
const answer = (url: string | null | Error) =>
  vi.mocked(invoke).mockImplementation((async (cmd: string) => {
    if (cmd !== "file_github_url") return undefined;
    if (url instanceof Error) throw url.message;
    return url;
  }) as typeof invoke);

test("opens the file's GitHub page", async () => {
  answer(URL);
  render(<FileGitHubButton project="p1" path="/r/README.md" />);
  fireEvent.click(await screen.findByRole("button", { name: "Open on GitHub" }));
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("file_github_url", { id: "p1", path: "/r/README.md" });
  expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: URL });
});

test("shows nothing for a file that is not on GitHub, or when asking fails", async () => {
  for (const reply of [null, new Error("not inside")]) {
    answer(reply);
    const { container, unmount } = render(<FileGitHubButton project="p1" path="/r/notes.txt" />);
    await vi.waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("file_github_url", { id: "p1", path: "/r/notes.txt" }));
    expect(container.innerHTML).toBe("");
    unmount();
  }
});
