import { expect, it, vi } from "vitest";
import { fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { Updates } from "./about";

// The update button's hover lists every pending version's items, chores included, each with its icon.
it("lists chore items in the update button's hover with the chore icon", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) =>
    cmd === "update_status"
      ? {
          version: "0.217.0",
          status: {
            state: "available",
            version: "0.217.3",
            failed: null,
            notes: [
              { version: "0.217.3", items: ["refactor: split the queue column", "Plain title with no prefix"] },
              { version: "0.217.2", items: ["fix: stop the log jumping", "chore: bump a dependency"] },
              { version: "0.217.1", items: ["feat: show chores in the hover"] },
            ],
          },
        }
      : undefined,
  );
  render(<Updates />);
  const button = await screen.findByRole("button", { name: "Update to 0.217.3 and restart" });
  fireEvent.pointerEnter(button, { pointerType: "mouse" });

  const popover = document.getElementById("whats-new") as HTMLElement;
  await waitFor(() => expect(popover.hidden).toBe(false));
  const sections = within(popover).getAllByRole("heading", { level: 3 });
  expect(sections.map((h) => h.textContent?.split(" · ")[0])).toEqual(["Version 0.217.3", "Version 0.217.2", "Version 0.217.1"]);

  const items = popover.querySelectorAll("li");
  expect([...items].map((li) => li.querySelector("span")?.textContent)).toEqual([
    "split the queue column",
    "stop the log jumping",
    "bump a dependency",
    "show chores in the hover",
  ]);
  expect(popover.querySelectorAll("li.whats-new-chore")).toHaveLength(2);
  expect(within(popover).getAllByRole("img", { name: "Chore" })).toHaveLength(2);
  expect(within(popover).getAllByRole("img", { name: "Feature" })).toHaveLength(1);
  expect(within(popover).getAllByRole("img", { name: "Bug fix" })).toHaveLength(1);
});
