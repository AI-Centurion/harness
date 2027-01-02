import { beforeEach, describe, expect, test, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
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
    messaging_enabled: () => false,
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

  test("someone who cannot change the project reads only that it has no context yet", () => {
    page("read");
    expect(screen.getByText("This project has no context yet. Only its owner can add some.")).toBeTruthy();
    expect(screen.queryByRole("heading", { name: "Add context to Alpha" })).toBeNull();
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
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "acme/widgets", dependabot: true }], expect.any(Function));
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

  test("Clone adds any repository typed as owner/repo, with the Dependabot box's choice", async () => {
    const { onAdd } = page();
    fireEvent.click(screen.getByRole("checkbox", { name: "Show Dependabot pull requests" }));
    fireEvent.change(screen.getByRole("textbox", { name: "Any repository" }), { target: { value: " someone/thing " } });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "Clone" })));
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "someone/thing", dependabot: false }], expect.any(Function));
  });

  test("New repository creates a private repository in the account and adds it", async () => {
    const { onAdd } = page();
    const acme = await screen.findByRole("region", { name: "acme" });
    fireEvent.click(within(acme).getByRole("button", { name: "+ New repository" }));
    fireEvent.change(within(acme).getByRole("textbox", { name: "New repository in acme" }), { target: { value: "fresh" } });
    await act(async () => fireEvent.click(within(acme).getByRole("button", { name: "Create" })));
    expect(vi.mocked(invoke)).toHaveBeenCalledWith("create_github_repo", { owner: "acme", name: "fresh" });
    expect(onAdd).toHaveBeenCalledWith([{ kind: "repo", value: "acme/fresh", dependabot: true }], expect.any(Function));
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
    expect(onAdd).toHaveBeenCalledWith([{ kind: "folder", value: "/src/c", dependabot: true }], expect.any(Function));
    await within(place).findByRole("button", { name: "✓ Added /src/c" });
  });

  test("Add a place adds the folder the picker gives as another place", async () => {
    page();
    await screen.findByRole("region", { name: "/src" });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "+ Add a place" })));
    await waitFor(() => expect(screen.getByRole("region", { name: "/other" })).toBeTruthy());
    expect(within(screen.getByRole("region", { name: "/other" })).getByText("No folders here yet.")).toBeTruthy();
  });

  test("an account list that fails to load shows why", async () => {
    serve({
      github_owners: () => {
        throw "gh is not signed in";
      },
    });
    page();
    expect(await screen.findByText("gh is not signed in")).toBeTruthy();
    expect(screen.queryByText("Loading your GitHub accounts…")).toBeNull();
  });

  test("each account card says when its repositories cannot be listed or there are none", async () => {
    serve({
      owner_repos: ({ owner }) => {
        if (owner === "acme") throw "rate limited";
        return [];
      },
    });
    page();
    expect(await within(await screen.findByRole("region", { name: "acme" })).findByText("rate limited")).toBeTruthy();
    expect(await within(screen.getByRole("region", { name: "me" })).findByText("No repositories yet.")).toBeTruthy();
  });

  test("a search answer naming a repository no shown account has is left out", async () => {
    serve({ rank_repos: () => ["ghost/repo", "acme/widgets"] });
    page();
    await screen.findByRole("button", { name: "Add acme/widgets" });
    fireEvent.change(screen.getByRole("searchbox", { name: "Search repositories" }), { target: { value: "w" } });
    const found = await screen.findByRole("region", { name: "Matching repositories" });
    expect(within(found).getAllByRole("button").map((b) => b.getAttribute("aria-label"))).toEqual(["Add acme/widgets"]);
  });

  test("a blank repository or name adds and creates nothing, and a repository being added or added is not added again", async () => {
    let finish = () => {};
    const onAdd = vi.fn(
      (_items: ContextToAdd[], onProgress: ContextProgress) =>
        new Promise<void>((resolve) => {
          finish = () => (onProgress(0, null), resolve());
        }),
    );
    render(<NewProjectPage name="Alpha" onAdd={onAdd} onChat={() => {}} onNewItem={() => {}} />);
    const any = screen.getByRole("textbox", { name: "Any repository" });
    fireEvent.submit(any.closest("form")!);
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    fireEvent.submit(within(place).getByRole("textbox", { name: "New folder in /src" }).closest("form")!);
    expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "create_folder")).toBe(false);
    for (let i = 0; i < 2; i++) {
      fireEvent.change(any, { target: { value: "acme/one" } });
      fireEvent.click(screen.getByRole("button", { name: "Clone" }));
    }
    await act(async () => finish());
    fireEvent.change(any, { target: { value: "acme/one" } });
    fireEvent.click(screen.getByRole("button", { name: "Clone" }));
    expect(onAdd).toHaveBeenCalledTimes(1);
  });

  test("a name submitted twice while it is being created is created once", async () => {
    let created = () => {};
    serve({ create_folder: () => new Promise((resolve) => (created = () => resolve("/src/c"))) });
    page();
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    const form = within(place).getByRole("textbox", { name: "New folder in /src" }).closest("form")!;
    fireEvent.change(within(place).getByRole("textbox", { name: "New folder in /src" }), { target: { value: "c" } });
    fireEvent.submit(form);
    expect(within(place).getByRole("button", { name: "Creating…" })).toBeTruthy();
    fireEvent.submit(form);
    await act(async () => created());
    expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "create_folder")).toHaveLength(1);
  });

  test("two added say they are in the project", async () => {
    page();
    const widgets = await screen.findByRole("button", { name: "Add acme/widgets" });
    await act(async () => fireEvent.click(widgets));
    await act(async () => fireEvent.click(await screen.findByRole("button", { name: "Add /src/a" })));
    expect(screen.getByRole("status").textContent).toContain("widgets, a are in Alpha.");
  });

  test("places that cannot be listed, a place that cannot be read, and a search no folder matches", async () => {
    serve({
      folder_places: () => {
        throw "database locked";
      },
    });
    page();
    expect(await screen.findByText("database locked")).toBeTruthy();
    cleanup();
    serve({ folder_places: () => [{ location: "/gone", folders: [], error: "No such folder" }, { location: "/src", folders: [{ name: "a", path: "/src/a" }], error: null }] });
    page();
    expect(await within(await screen.findByRole("region", { name: "/gone" })).findByText("No such folder")).toBeTruthy();
    fireEvent.change(screen.getByRole("searchbox", { name: "Search folders" }), { target: { value: "zzz" } });
    expect(screen.queryByRole("region", { name: "/src" })).toBeNull();
  });

  test("a folder that cannot be created keeps the form open with the error", async () => {
    serve({
      create_folder: () => {
        throw "already exists";
      },
    });
    page();
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    fireEvent.change(within(place).getByRole("textbox", { name: "New folder in /src" }), { target: { value: "a" } });
    await act(async () => fireEvent.click(within(place).getByRole("button", { name: "Create" })));
    expect(within(place).getByRole("alert").textContent).toBe("already exists");
  });

  test("Add a place does nothing when the picker is cancelled, and says why when the place cannot be added", async () => {
    serve({ pick_folder: () => null });
    page();
    await screen.findByRole("region", { name: "/src" });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "+ Add a place" })));
    expect(vi.mocked(invoke).mock.calls.some(([c]) => c === "add_folder_place")).toBe(false);
    cleanup();
    serve({
      add_folder_place: () => {
        throw "not a folder";
      },
    });
    page();
    await screen.findByRole("region", { name: "/src" });
    await act(async () => fireEvent.click(screen.getByRole("button", { name: "+ Add a place" })));
    expect(await screen.findByText("not a folder")).toBeTruthy();
  });

  test("a saved choice of accounts that is not a list, or not JSON, shows the two most used only", async () => {
    for (const saved of ['"labs"', "{oops", "[3]"]) {
      localStorage.setItem("newProjectOwners", saved);
      page();
      await screen.findByRole("region", { name: "me" });
      expect(screen.queryByRole("region", { name: "labs" })).toBeNull();
      cleanup();
    }
  });

  test("a saved choice keeps only the names of accounts below the two most used", async () => {
    localStorage.setItem("newProjectOwners", JSON.stringify([3, "labs", "acme"]));
    page();
    await screen.findByRole("region", { name: "labs" });
    expect(screen.getAllByRole("region", { name: "acme" })).toHaveLength(1);
  });

  test("Escape closes a new name's form", async () => {
    page();
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    const field = within(place).getByRole("textbox", { name: "New folder in /src" });
    fireEvent.keyDown(field, { key: "a" });
    expect(within(place).getByRole("textbox", { name: "New folder in /src" })).toBeTruthy();
    fireEvent.keyDown(field, { key: "Escape" });
    expect(within(place).queryByRole("textbox", { name: "New folder in /src" })).toBeNull();
  });

  test("a row is marked added only once added, and a repository row shows its details under its name where a folder row shows none", async () => {
    page();
    const add = await screen.findByRole("button", { name: "Add acme/widgets" });
    const row = add.closest("li")!;
    expect(row.className).toBe("");
    expect(screen.queryByRole("status")).toBeNull();
    expect(row.querySelector("small")?.textContent).toBeTruthy();
    const folder = (await screen.findByRole("button", { name: "Add /src/a" })).closest("li")!;
    expect(folder.querySelector("small")).toBeNull();
    await act(async () => fireEvent.click(add));
    expect(row.className).toBe("added");
    expect(folder.className).toBe("");
  });

  test("each column says it is loading until its list arrives, and shows an error only when there is one", async () => {
    page();
    const github = screen.getByRole("region", { name: "GitHub" });
    const folders = screen.getByRole("region", { name: "Folders on this Mac" });
    expect(within(github).getByText("Loading your GitHub accounts…")).toBeTruthy();
    expect(within(folders).getByText("Loading…")).toBeTruthy();
    await within(folders).findByRole("region", { name: "/src" });
    await within(github).findByRole("button", { name: "Add acme/widgets" });
    expect(within(github).queryByText("Loading your GitHub accounts…")).toBeNull();
    expect(within(folders).queryByText("Loading…")).toBeNull();
    expect(github.querySelector("p.error")).toBeNull();
    expect(folders.querySelector("p.error")).toBeNull();
  });

  test("a column whose list fails shows the error in its own line and no loading line", async () => {
    serve({
      github_owners: () => {
        throw "gh is not signed in";
      },
      folder_places: () => {
        throw "database locked";
      },
    });
    page();
    const folders = screen.getByRole("region", { name: "Folders on this Mac" });
    const github = screen.getByRole("region", { name: "GitHub" });
    await within(folders).findByText("database locked");
    await within(github).findByText("gh is not signed in");
    expect(folders.querySelector("p.error")?.textContent).toBe("database locked");
    expect(github.querySelector("p.error")?.textContent).toBe("gh is not signed in");
    expect(within(folders).queryByText("Loading…")).toBeNull();
  });

  test("with every account shown there is no menu of other accounts", async () => {
    serve({ github_owners: () => OWNERS.slice(0, 2) });
    page();
    await screen.findByRole("button", { name: "Add me/notes" });
    expect(screen.queryByRole("combobox", { name: "Show another organisation" })).toBeNull();
  });

  test("Create stays off until the new name has a letter", async () => {
    page();
    const place = await screen.findByRole("region", { name: "/src" });
    fireEvent.click(within(place).getByRole("button", { name: "+ New folder" }));
    const create = within(place).getByRole("button", { name: "Create" });
    expect(create).toHaveProperty("disabled", true);
    fireEvent.change(within(place).getByRole("textbox", { name: "New folder in /src" }), { target: { value: "  " } });
    expect(create).toHaveProperty("disabled", true);
    fireEvent.change(within(place).getByRole("textbox", { name: "New folder in /src" }), { target: { value: "c" } });
    expect(create).toHaveProperty("disabled", false);
  });

  test("showing a second other account keeps the first one shown and saved", async () => {
    serve({ github_owners: () => [...OWNERS, { login: "extra", personal: false, recent_pull_requests: 0 }], owner_repos: () => [] });
    page();
    const menu = await screen.findByRole("combobox", { name: "Show another organisation" });
    fireEvent.change(menu, { target: { value: "labs" } });
    fireEvent.change(await screen.findByRole("combobox", { name: "Show another organisation" }), { target: { value: "extra" } });
    expect(await screen.findByRole("region", { name: "extra" })).toBeTruthy();
    expect(screen.getByRole("region", { name: "labs" })).toBeTruthy();
    expect(JSON.parse(localStorage.getItem("newProjectOwners")!)).toEqual(["labs", "extra"]);
  });

  test("the forms for a new repository and a new folder start closed", async () => {
    page();
    await screen.findByRole("region", { name: "/src" });
    await screen.findByRole("button", { name: "Add acme/widgets" });
    expect(screen.queryByRole("textbox", { name: "New folder in /src" })).toBeNull();
    expect(screen.queryByRole("textbox", { name: "New repository in acme" })).toBeNull();
  });
});
