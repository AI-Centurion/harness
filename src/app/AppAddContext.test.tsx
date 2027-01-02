import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import App from "../App";
import { googleAnswers } from "../mock/google";
import { project, serve, select } from "./App.helpers";

describe("Add project context", () => {
  beforeEach(() => {
    HTMLDialogElement.prototype.showModal = function () {
      this.open = true;
    };
    HTMLDialogElement.prototype.close = function () {
      this.open = false;
      this.dispatchEvent(new Event("close"));
    };
  });

  // An empty project, whose page lists acme's repositories and the folders in /src; cloning acme/bad fails, and adding
  // /src/locked fails.
  function emptyProject() {
    const contexts: { path: string; tmux_session: null }[] = [];
    serve({
      projects: [project("p1", "Alpha", { project_contexts: contexts })],
      more: {
        repo_suggestions: () => [],
        save_collapsed_groups: () => null,
        github_owners: () => [{ login: "acme", personal: false, recent_pull_requests: 3 }],
        owner_repos: () => [{ nameWithOwner: "acme/good", updatedAt: "2026-12-01T00:00:00Z", isPrivate: false }],
        folder_places: () => [{ location: "/src", folders: [{ name: "a", path: "/src/a", dependabot: true }], error: null }],
        folder_options: () => ({ location: "/src", folders: [{ name: "a", path: "/src/a" }, { name: "locked", path: "/src/locked", dependabot: true }] }),
        clone_repo: ({ repo }) => {
          if (repo === "acme/bad") throw "clone failed";
          return `/src/${String(repo).split("/")[1]}`;
        },
        add_project_context: ({ path }) => {
          if (path === "/src/locked") throw "not allowed";
          contexts.push({ path: path as string, tmux_session: null });
          return true;
        },
      },
    });
    select("p1");
    render(<App />);
  }
  const lists = () => vi.mocked(invoke).mock.calls.filter(([c]) => c === "list_projects").length;
  const tab = (name: string) => screen.getByRole("tab", { name }).getAttribute("aria-selected");

  test("an empty project's page clones a listed repository into the project, then offers a chat", async () => {
    emptyProject();
    const add = await screen.findByRole("button", { name: "Add acme/good" });
    await act(async () => fireEvent.click(add));
    await screen.findByRole("button", { name: "✓ Added acme/good" });
    const order = vi.mocked(invoke).mock.calls.filter(([c]) => c === "clone_repo" || c === "add_project_context").map(([c, a]) => [c, a]);
    expect(order).toEqual([
      ["clone_repo", { id: "p1", repo: "acme/good" }],
      ["add_project_context", { id: "p1", path: "/src/good", dependabot: true }],
    ]);
    expect(screen.getByRole("status").textContent).toContain("good is in Alpha.");
    expect(screen.getByRole("button", { name: "Start a chat" })).toBeTruthy();
  });

  test("an empty project's page adds a folder from a place, and offers no Remote Control or cloud session", async () => {
    emptyProject();
    const add = await screen.findByRole("button", { name: "Add /src/a" });
    await act(async () => fireEvent.click(add));
    await screen.findByRole("button", { name: "✓ Added /src/a" });
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "add_project_context").map(([, a]) => a)).toEqual([{ id: "p1", path: "/src/a", dependabot: true }]);
    expect(screen.queryByRole("button", { name: /Remote Control session/ })).toBeNull();
    expect(screen.queryByRole("button", { name: /cloud session/ })).toBeNull();
  });

  test("the + on a project's Project context heading opens the dialog on Repo", async () => {
    serve({ projects: [project("p1", "Alpha")], more: { repo_suggestions: () => [], folder_options: () => ({ location: "/src", folders: [] }) } });
    select("p1");
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Add project context" }));
    expect(tab("Repo")).toBe("true");
    expect(screen.getByRole("heading", { name: "Add project context" })).toBeTruthy();
  });

  test("Add to project clones each repository, adds each item in order, and loads the projects once at the end", async () => {
    emptyProject();
    fireEvent.click(await screen.findByRole("button", { name: "Add project context" }));
    const field = screen.getByRole("combobox", { name: "Repository" });
    for (const repo of ["acme/good", "acme/bad"]) {
      fireEvent.change(field, { target: { value: repo } });
      fireEvent.click(screen.getByRole("button", { name: "Add to list" }));
    }
    fireEvent.click(screen.getByRole("tab", { name: "Folder" }));
    fireEvent.click(await screen.findByRole("option", { name: "a" }));
    fireEvent.click(screen.getByRole("option", { name: "locked" }));
    const before = lists();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Add to project" })));
    await waitFor(() => expect(lists()).toBe(before + 1));
    const order = vi.mocked(invoke).mock.calls.filter(([c]) => c === "clone_repo" || c === "add_project_context").map(([c, a]) => [c, a]);
    expect(order).toEqual([
      ["clone_repo", { id: "p1", repo: "acme/good" }],
      ["add_project_context", { id: "p1", path: "/src/good", dependabot: true }],
      ["clone_repo", { id: "p1", repo: "acme/bad" }],
      ["add_project_context", { id: "p1", path: "/src/a", dependabot: true }],
      ["add_project_context", { id: "p1", path: "/src/locked", dependabot: true }],
    ]);
    // The two that failed stay on the list with their errors, and the dialog stays open.
    expect(screen.getByText("clone failed")).toBeTruthy();
    expect(screen.getByText("not allowed")).toBeTruthy();
    expect(Array.from(document.querySelectorAll(".staged-name")).map((n) => n.textContent)).toEqual(["acme/bad", "locked"]);
    expect(screen.getAllByText("good").length).toBeGreaterThan(0);
  });

  test("a Google Drive document is added by its id, and one Google refuses stays on the list", async () => {
    const google = googleAnswers(() => true);
    serve({
      projects: [project("p1", "Alpha")],
      more: {
        messaging_enabled: () => true,
        repo_suggestions: () => [],
        folder_options: () => ({ location: "/src", folders: [] }),
        ...google,
        add_drive_context: (a) => google.add_drive_context(a.file === "launch-plan" ? { ...a, file: "deleted" } : a),
      },
    });
    select("p1");
    render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Add project context" }));
    fireEvent.click(await screen.findByRole("tab", { name: "Google Drive" }));
    fireEvent.click(await screen.findByRole("option", { name: /Recipe app brief/ }));
    fireEvent.click(screen.getByRole("option", { name: /Launch plan/ }));
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Add to project" })));
    await screen.findByText("Google refused this: File not found.");
    const added = vi.mocked(invoke).mock.calls.filter(([c]) => c === "add_drive_context").map(([, a]) => a);
    expect(added).toEqual([{ id: "p1", file: "brief" }, { id: "p1", file: "launch-plan" }]);
    expect(Array.from(document.querySelectorAll(".staged-name")).map((n) => n.textContent)).toEqual(["Launch plan"]);
  });
});
