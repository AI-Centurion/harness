import { beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { serve, select, THREE } from "./App.helpers";
import { stubDialogElement } from "../test/dialogElement";

// Cmd+F opens the find bar and Cmd+, the Settings panel, on a Mac.
vi.mock("./Sidebar", async (original) => ({ ...(await original<typeof import("./Sidebar")>()), isMac: true }));

// jsdom has no modal dialogs and no CSS Custom Highlight API, which the find bar marks its matches with.
beforeEach(() => {
  stubDialogElement();
  vi.stubGlobal("Highlight", class {});
  vi.stubGlobal("CSS", { highlights: new Map() });
});

const press = (key: string) => fireEvent.keyDown(document.body, { key, metaKey: true });

test("Cmd+F opens the find bar, and its close button shuts it", async () => {
  select("p1");
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  expect(screen.queryByRole("search")).toBeNull();
  press("f");
  expect(await screen.findByRole("textbox", { name: "Find on screen" })).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Close find" }));
  await waitFor(() => expect(screen.queryByRole("search")).toBeNull());
});

test("Cmd+, opens the Settings panel", async () => {
  select("p1");
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  expect(document.querySelector("dialog.settings-window")).toBeNull();
  press(",");
  await waitFor(() => expect(document.querySelector("dialog.settings-window")).not.toBeNull());
});
