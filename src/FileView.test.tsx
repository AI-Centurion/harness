// The file viewer (files.tsx FileView): a file from a file tree or an important Markdown file, with Tauri's back end mocked.
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { beforeEach, expect, test, vi } from "vitest";
import { FileView } from "./files";

// jsdom has no modal dialogs.
beforeEach(() => {
  localStorage.clear();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

type Answers = Record<string, (args: any) => unknown>;
const backend = (answers: Answers) =>
  vi.mocked(invoke).mockImplementation((async (cmd: string, args?: unknown) => {
    if (!(cmd in answers)) return undefined;
    return answers[cmd](args);
  }) as typeof invoke);
const calls = (cmd: string) => vi.mocked(invoke).mock.calls.filter(([c]) => c === cmd).map(([, a]) => a);
const file = (text: string, truncated = false) => () => ({ text, truncated });

const view = (over: Partial<Parameters<typeof FileView>[0]> = {}) =>
  render(<FileView cwd="/w" path="/w/notes.txt" name="notes.txt" project="p1" onSent={vi.fn()} onChat={async () => true} {...over} />);

test("a file from a file tree is read with read_file, shown as text, with the GitHub button", async () => {
  backend({ read_file: file("plain words"), file_github_url: () => "https://github.com/acme/widgets/blob/main/notes.txt" });
  view({ tree: true });
  expect(screen.getByText("Loading…")).toBeTruthy();
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("notes.txt");
  const contents = screen.getByLabelText("Contents of notes.txt");
  expect(contents.querySelector("pre.file-text")!.textContent).toBe("plain words");
  expect(contents.getAttribute("tabindex")).toBe("0");
  expect(calls("read_file")[0]).toEqual({ cwd: "/w", number: undefined, path: "/w/notes.txt", id: "p1" });
  expect(calls("read_markdown")).toEqual([]);
  const actions = () => [...document.querySelectorAll(".actions button")].map((b) => b.getAttribute("aria-label") ?? b.textContent);
  await waitFor(() => expect(actions()).toEqual(["Open on GitHub", "Chat", "Request changes"]));
  expect(screen.queryByText(/longer than 256 KB/)).toBeNull();
});

test("an important Markdown file is read with read_markdown and rendered, and says when it is cut short", async () => {
  backend({ read_markdown: file("# Title\n\nBody", true), file_github_url: () => null });
  view({ path: "/w/README.md", name: "README.md" });
  expect((await screen.findByRole("heading", { level: 1 })).textContent).toBe("Title");
  expect(calls("read_markdown")[0]).toEqual({ cwd: "/w", number: undefined, path: "/w/README.md", id: "p1" });
  expect(screen.getByText("This file is longer than 256 KB; the rest is not shown.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Open on GitHub" })).toBeNull();
});

test("shows why the file could not be read", async () => {
  backend({
    read_file: () => {
      throw "/w/notes.txt is not inside a folder of the project's context.";
    },
  });
  view({ tree: true });
  expect(await screen.findByText("/w/notes.txt is not inside a folder of the project's context.")).toBeTruthy();
  expect(screen.queryByRole("button", { name: "Request changes" })).toBeNull();
});

test("Request changes adds a queue item naming the file, and closing the dialog puts the focus back", async () => {
  const onSent = vi.fn();
  backend({ read_file: file("x"), add_queue_item: () => 7 });
  view({ tree: true, onSent });
  const request = await screen.findByRole("button", { name: "Request changes" });
  expect(screen.queryByText("What should change in notes.txt?")).toBeNull();
  fireEvent.click(request);
  expect(screen.getByText("What should change in notes.txt?")).toBeTruthy();
  expect(screen.getByText("Added to the bottom of the project's queue.")).toBeTruthy();
  fireEvent.change(screen.getByRole("textbox"), { target: { value: "Fix the typo." } });
  fireEvent.click(screen.getByRole("button", { name: "Send" }));
  await waitFor(() => expect(onSent).toHaveBeenCalledTimes(1));
  expect(calls("add_queue_item")).toEqual([{ project: "p1", text: "/w/notes.txt: Fix the typo.", images: [] }]);
  expect(screen.queryByText("What should change in notes.txt?")).toBeNull();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Request changes" }));
});

test("an image from a file tree is drawn from read_file_image, not polled as text, and read again for another path", async () => {
  backend({ read_file_image: ({ path }) => `data:image/png;base64,${path}`, file_github_url: () => null });
  const { rerender } = view({ tree: true, path: "/w/logo.PNG", name: "logo.PNG" });
  expect((await screen.findByRole("heading", { level: 2 })).textContent).toBe("logo.PNG");
  const image = (await screen.findByAltText("logo.PNG")) as HTMLImageElement;
  expect(image.src).toBe("data:image/png;base64,/w/logo.PNG");
  expect(image.closest(".log")!.getAttribute("aria-label")).toBe("Contents of logo.PNG");
  expect(screen.getByRole("button", { name: "Request changes" })).toBeTruthy();
  expect(calls("read_file")).toEqual([]);
  rerender(<FileView cwd="/w" path="/w/b.svg" name="b.svg" project="p1" tree onSent={vi.fn()} onChat={async () => true} />);
  expect(((await screen.findByAltText("b.svg")) as HTMLImageElement).src).toBe("data:image/png;base64,/w/b.svg");
  expect(calls("read_file_image")).toEqual([{ id: "p1", path: "/w/logo.PNG" }, { id: "p1", path: "/w/b.svg" }]);
});

test("says why an image could not be read", async () => {
  backend({
    read_file_image: () => {
      throw "The image is larger than 10 MB.";
    },
  });
  view({ tree: true, path: "/w/big.png", name: "big.png" });
  expect(await screen.findByText("The image is larger than 10 MB.")).toBeTruthy();
});
