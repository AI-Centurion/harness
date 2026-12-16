import { expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { makeServer } from "../mock/fixtures";
import { project, serve, select } from "./App.helpers";

const lists = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_projects").length;

// Alpha with two servers; stopping `fails` throws, any other takes it off the list.
function withServers() {
  let servers = [makeServer(1, "p1", "site", "http://127.0.0.1:8767"), makeServer(2, "p1", "fails", "http://127.0.0.1:9000")];
  serve({
    projects: [],
    more: {
      stop_server: ({ id }) => {
        if (id === 2) throw "could not stop it";
        servers = servers.filter((s) => s.id !== id);
        return null;
      },
    },
  });
  const base = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async (cmd, args) => (cmd === "list_projects" ? [project("p1", "Alpha", { servers })] : base(cmd, args)));
  select("p1");
  render(<App />);
}

test("deleting a server stops it and loads the projects again; a failure shows on the project's row", async () => {
  withServers();
  fireEvent.click(await screen.findByRole("button", { name: "2 servers of Alpha" }));
  const before = lists();
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Delete site" })));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "stop_server").map(([, a]) => a)).toEqual([{ id: 1 }]);
  await waitFor(() => expect(screen.getByRole("button", { name: "1 server of Alpha" })).toBeTruthy());
  expect(lists()).toBeGreaterThan(before);
  fireEvent.click(screen.getByRole("button", { name: "1 server of Alpha" }));
  await act(async () => fireEvent.click(screen.getByRole("button", { name: "Delete fails" })));
  expect(await screen.findByText("could not stop it")).toBeTruthy();
});

test("removing an important file loads the projects again", async () => {
  let files = ["/r/notes.md"];
  serve({ projects: [], more: { markdown_files: () => [], remove_important_file: ({ path }) => void (files = files.filter((f) => f !== path)) } });
  const base = vi.mocked(invoke).getMockImplementation()!;
  vi.mocked(invoke).mockImplementation(async (cmd, args) =>
    cmd === "list_projects" ? [project("p1", "Alpha", { project_contexts: [{ path: "/r", tmux_session: null }], files })] : base(cmd, args),
  );
  select("p1");
  render(<App />);
  const remove = await screen.findByRole("button", { name: "Remove notes.md from important files (the file stays on disk)" });
  await act(async () => fireEvent.click(remove));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "remove_important_file").map(([, a]) => a)).toEqual([{ id: "p1", path: "/r/notes.md" }]);
  await waitFor(() => expect(screen.queryByRole("button", { name: /Remove notes.md/ })).toBeNull());
});
