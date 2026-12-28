import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import type { ContextProgress, ContextToAdd } from "../dialogs";
import { MeContext, OWNER } from "../sharing";
import { NewProjectPage } from "../newProject";

const OWNERS = [
  { login: "acme", personal: false, recent_pull_requests: 4 },
  { login: "me", personal: true, recent_pull_requests: 0 },
  { login: "labs", personal: false, recent_pull_requests: 0 },
];
const repo = (nameWithOwner: string) => ({ nameWithOwner, updatedAt: "2026-12-01T00:00:00Z", isPrivate: true });

// The back end: three accounts, one place with two folders, and a second place the folder picker gives.
function serve(more: Record<string, (args: Record<string, unknown>) => unknown> = {}) {
  const repos: Record<string, ReturnType<typeof repo>[]> = { acme: [repo("acme/widgets"), repo("acme/gadgets")], me: [repo("me/notes")], labs: [repo("labs/lab")] };
  const places = [{ location: "/src", folders: [{ name: "a", path: "/src/a" }, { name: "b", path: "/src/b" }], error: null }];
  const answers: Record<string, (args: Record<string, unknown>) => unknown> = {
    github_owners: () => OWNERS,
    owner_repos: ({ owner }) => [...repos[owner as string]],
    rank_repos: ({ query, repos }) => (repos as string[]).filter((r) => r.includes(query as string)),
    folder_places: () => places.map((p) => ({ ...p, folders: [...p.folders] })),
    pick_folder: () => "/other",
    add_folder_place: ({ path }) => places.push({ location: path as string, folders: [], error: null }),
    create_folder: ({ location, name }) => (places[0].folders.push({ name: name as string, path: `${location}/${name}` }), `${location}/${name}`),
    create_github_repo: ({ owner, name }) => (repos[owner as string].unshift(repo(`${owner}/${name}`)), `${owner}/${name}`),
    ...more,
  };
  vi.mocked(invoke).mockImplementation(async (cmd: string, args?: unknown) => {
    if (!answers[cmd]) throw new Error(`not mocked: ${cmd}`);
    return answers[cmd](args as Record<string, unknown>);
  });
}

// The page, with an `onAdd` that fails for acme/gadgets and adds everything else.
function page(access: "full" | "read" = "full") {
  const onAdd = vi.fn(async (items: ContextToAdd[], onProgress: ContextProgress) => {
    for (const [i, item] of items.entries()) onProgress(i, item.value === "acme/gadgets" ? "clone failed" : null);
  });
  const onChat = vi.fn();
  render(
    <MeContext.Provider value={{ ...OWNER, access }}>
      <NewProjectPage name="Alpha" onAdd={onAdd} onChat={onChat} onNewItem={() => {}} />
    </MeContext.Provider>,
  );
  return { onAdd, onChat };
}

describe("NewProjectPage", () => {
  beforeEach(() => {
    localStorage.clear();
    serve();
  });

  test("someone who cannot change the project reads only that it has no code yet", () => {
    page("read");
    expect(screen.getByText("This project has no code yet. Only its owner can add a repository or folder.")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Add code to Alpha" })).toBeNull();
  });

  test("shows the two most used accounts with their latest repositories, and the other account in the menu", async () => {
    page();
    const acme = await screen.findByRole("region", { name: "acme" });
    await within(acme).findByText("widgets");
    expect(within(acme).getByText("organisation · 4 pull requests of yours this month")).toBeTruthy();
    expect(await within(screen.getByRole("region", { name: "me" })).findByText("your own account")).toBeTruthy();
    expect(screen.queryByRole("region", { name: "labs" })).toBeNull();
    fireEvent.change(screen.getByRole("combobox", { name: "Show another organisation" }), { target: { value: "labs" } });
    await within(await screen.findByRole("region", { name: "labs" })).findByText("lab");
    expect(JSON.parse(localStorage.getItem("newProjectOwners")!)).toEqual(["labs"]);
  });

  test("Add puts a repository in the project and the banner offers a chat; a failed one shows its error and Try again", async () => {
    const { onAdd, onChat } = page();
    const add = await screen.findByRole("button", { name: "Add acme/widgets" });
    await act(async () => fireEvent.click(add));
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "acme/widgets" }], expect.any(Function));
    expect(screen.getByRole("button", { name: "✓ Added acme/widgets" })).toHaveProperty("disabled", true);
    expect(screen.getByRole("status").textContent).toContain("widgets is in Alpha.");
    fireEvent.click(screen.getByRole("button", { name: "Start a chat" }));
    expect(onChat).toHaveBeenCalled();
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Add acme/gadgets" })));
    expect(screen.getByRole("alert").textContent).toBe("clone failed");
    expect(screen.getByRole("button", { name: "Try again acme/gadgets" })).toBeTruthy();
  });

  test("the search lists the matching repositories of the shown accounts, by full name", async () => {
    page();
    await screen.findByRole("button", { name: "Add me/notes" });
    fireEvent.change(screen.getByRole("searchbox", { name: "Search repositories" }), { target: { value: "gad" } });
    const found = await screen.findByRole("region", { name: "Matching repositories" });
    expect(within(found).getByText("acme/gadgets")).toBeTruthy();
    expect(within(found).queryByText("acme/widgets")).toBeNull();
    fireEvent.change(screen.getByRole("searchbox", { name: "Search repositories" }), { target: { value: "zzz" } });
    expect(await screen.findByText("No repository of the accounts shown matches.")).toBeTruthy();
  });

  test("Clone adds any repository typed as owner/repo", async () => {
    const { onAdd } = page();
    fireEvent.change(screen.getByRole("textbox", { name: "Any repository" }), { target: { value: " someone/thing " } });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Clone" })));
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "someone/thing" }], expect.any(Function));
  });

  test("New repository creates a private repository in the account and adds it", async () => {
    const { onAdd } = page();
    const acme = await screen.findByRole("region", { name: "acme" });
    fireEvent.click(within(acme).getByRole("button", { name: "+ New repository" }));
    fireEvent.change(within(acme).getByRole("textbox", { name: "New repository in acme" }), { target: { value: "fresh" } });
    await act(async () => fireEvent.click(within(acme).getByRole("button", { name: "Create" })));
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_github_repo", { owner: "acme", name: "fresh" });
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "acme/fresh" }], expect.any(Function));
    await within(acme).findByText("fresh");
  });

  test("a repository that cannot be created keeps the form open with the error", async () => {
    serve({
      create_github_repo: () => {
        throw "name already exists";
      },
    });
    page();
    const acme = await screen.findByRole("region", { name: "acme" });
    fireEvent.click(within(acme).getByRole("button", { name: "+ New repository" }));
    fireEvent.change(within(acme).getByRole("textbox", { name: "New repository in acme" }), { target: { value: "widgets" } });
    await act(async () => fireEvent.click(within(acme).getByRole("button", { name: "Create" })));
    expect(within(acme).getByRole("alert").textContent).toBe("name already exists");
    fireEvent.click(within(acme).getByRole("button", { name: "Cancel" }));
    expect(within(acme).queryByRole("textbox", { name: "New repository in acme" })).toBeNull();
  });

  test("the folder search filters each place's folders, and New folder creates one and adds it", async () => {
    const { onAdd } = page();
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.change(screen.getByRole("searchbox", { name: "Search folders" }), { target: { value: "B" } });
    expect(within(place).queryByText("a")).toBeNull();
    expect(within(place).getByText("b")).toBeTruthy();
    fireEvent.change(screen.getByRole("searchbox", { name: "Search folders" }), { target: { value: "" } });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    fireEvent.change(within(place).getByRole("textbox", { name: "New folder in /src" }), { target: { value: "c" } });
    await act(async () => fireEvent.click(within(place).getByRole("button", { name: "Create" })));
    expect(onAdd).toHaveBeenCalledWith([{ kind: "folder", value: "/src/c" }], expect.any(Function));
    await within(place).findByRole("button", { name: "✓ Added /src/c" });
  });

  test("Add a place adds the folder the picker gives as another place", async () => {
    page();
    await screen.findByRole("region", { name: "/src" });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "+ Add a place" })));
    await waitFor(() => expect(screen.getByRole("region", { name: "/other" })).toBeTruthy());
    expect(within(screen.getByRole("region", { name: "/other" })).getByText("No folders here yet.")).toBeTruthy();
  });
});
