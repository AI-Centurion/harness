import { render, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { AskControls } from "./AskControls";

const show = (showShortcut: boolean) =>
  render(<AskControls name="Alpha" onTalk={() => {}} showShortcut={showShortcut} production={false} busy={false} onToggleProduction={() => {}} start={null} end={null} />);

test("New chat shows its keyboard shortcut, hidden from its name, and keeps it in the tooltip", () => {
  show(true);
  const button = screen.getByRole("button", { name: "New chat" });
  const hint = button.querySelector(".shortcut-hint");
  expect(hint?.textContent).toMatch(/^(⌘⇧|Ctrl\+Shift\+)N$/);
  expect(hint?.getAttribute("aria-hidden")).toBe("true");
  expect(button.title).toMatch(/\((⌘⇧|Ctrl\+Shift\+)N\)$/);
});

test("New chat shows no keyboard shortcut when the setting is off", () => {
  show(false);
  expect(screen.getByRole("button", { name: "New chat" }).querySelector(".shortcut-hint")).toBeNull();
});
