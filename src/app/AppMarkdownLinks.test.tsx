import { expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { Markdown } from "../markdown";
import { project, serve, select, stored } from "./App.helpers";

test("a Markdown link to a pull request of a repository with a folder here opens the pull request view", async () => {
  serve({ projects: [project("p1", "Alpha"), project("p2", "Beta")], origins: { "/p2": "o/r" } });
  select("p1");
  render(
    <>
      <App />
      <Markdown text="[the pull request](https://github.com/o/r/pull/7)" />
    </>,
  );
  await screen.findAllByText("Alpha");
  fireEvent.click(screen.getByText("the pull request"));
  await waitFor(() => expect(stored()).toEqual({ project: "p2", view: { session: "project", pr: 7, cwd: "/p2" }, brief: null }));
  expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "open_url")).toBe(false);
});

test("a Markdown link to a pull request of a repository with no folder here opens in the browser", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  select("p1");
  render(
    <>
      <App />
      <Markdown text="[the pull request](https://github.com/o/r/pull/7)" />
    </>,
  );
  await screen.findAllByText("Alpha");
  fireEvent.click(screen.getByText("the pull request"));
  await waitFor(() => expect(vi.mocked(invoke)).toHaveBeenCalledWith("open_url", { url: "https://github.com/o/r/pull/7" }));
});
