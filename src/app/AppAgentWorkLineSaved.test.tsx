import { beforeEach, describe, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import { project, serve, called } from "./App.helpers";

// The collapsed-groups list loads when its module is imported, so each test imports the app anew.
beforeEach(() => vi.resetModules());

const PROJECTS = [project("p1", "Alpha"), project("p2", "Beta", { below_line: true })];
const line = () => document.querySelector("li.agent-line")!;
const beta = () => document.querySelector("li.row[data-id='p2']");

async function start(more: Record<string, () => unknown>) {
  serve({ projects: PROJECTS, more });
  const { default: App } = await import("../App");
  render(<App />);
  await screen.findAllByText("Alpha");
}

describe("hiding the projects below the agent work line", () => {
  test("is saved", async () => {
    const save = vi.fn(() => null);
    await start({ get_collapsed_groups: () => ["/"], save_collapsed_groups: save });
    fireEvent.click(line());
    await waitFor(() => expect(beta()).toBeNull());
    expect(line().textContent).toBe("agent work line (1)");
    expect(save).toHaveBeenLastCalledWith({ groups: expect.arrayContaining(["/Agent work line"]) });
  });

  test("is restored at the next start", async () => {
    await start({ get_collapsed_groups: () => ["/", "/Agent work line"], save_collapsed_groups: () => null });
    await waitFor(() => expect(line().textContent).toBe("agent work line (1)"));
    expect(beta()).toBeNull();
    fireEvent.click(line());
    await waitFor(() => expect(beta()).not.toBeNull());
  });

  test("still works, unsaved, when the list cannot be loaded, as for a guest", async () => {
    await start({});
    fireEvent.click(line());
    await waitFor(() => expect(beta()).toBeNull());
    fireEvent.click(line());
    await waitFor(() => expect(beta()).not.toBeNull());
    expect(called("save_collapsed_groups")).toBe(false);
  });
});
