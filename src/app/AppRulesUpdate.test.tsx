// The sidebar's rules update notice opens Settings with the update unfolded; Settings opened later from the sidebar's
// own button shows it folded.
import { expect, test } from "vitest";
import { act, fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { project, serve } from "./App.helpers";

const SETTINGS = {
  rules: "- Merged.",
  default_rules: "- Default.",
  folders_location: "/code",
  notify_mac: true,
  auto_update: false,
  keep_awake: true,
  chimes: true,
  show_shortcuts: true,
  show_system_project: false,
  overnight_enabled: false,
  overnight_threshold: 70,
  sharing: true,
  agents_at_once: 1,
  working_trees_total: 8,
  theme: "dark",
  personas: { personas: [], newer: {} },
  default_personas: [],
};
const UPDATE = { incoming_rules: ["- Merged."], kept_rules: [], replaced_rules: "- Mine.", seen: false };

const updateDetails = () => document.querySelector<HTMLDetailsElement>("details.rules-update");

test("the rules update notice opens Settings with the update unfolded, and the Settings button later opens it folded", async () => {
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
  Element.prototype.scrollIntoView = () => {};
  serve({
    projects: [project("p1", "Alpha")],
    settings: SETTINGS,
    more: {
      rules_last_update: () => UPDATE,
      mark_rules_update_seen: () => null,
      save_collapsed_groups: () => null,
      get_plugins: () => ({ org: [], yours: [], allowed: {} }),
    },
  });
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: "Rules for agents updated" }));
  await waitFor(() => expect(updateDetails()?.open).toBe(true));

  await act(async () => void document.querySelector("dialog.settings-window")!.dispatchEvent(new Event("cancel", { cancelable: true })));
  await waitFor(() => expect(updateDetails()).toBeNull());

  fireEvent.click(screen.getByRole("button", { name: /Settings$/ }));
  await waitFor(() => expect(updateDetails()?.open).toBe(false));
});
