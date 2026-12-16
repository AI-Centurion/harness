import { render, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";

const platform = vi.hoisted(() => ({ mac: true }));
vi.mock("../app/Sidebar", () => ({
  get isMac() {
    return platform.mac;
  },
}));

import { NewItemDialog } from "./NewItemDialog";

beforeEach(() => {
  localStorage.clear();
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
});

function hint(props: { talk?: boolean; subject?: string }) {
  const { container } = render(<NewItemDialog project="p1" name="Alpha" error={null} onAdd={async () => true} onClose={() => {}} {...props} />);
  return container.querySelector(".shortcut-hint")?.textContent;
}

test("the New item title is followed by the Mac shortcut", () => {
  platform.mac = true;
  expect(hint({})).toBe("⌘N");
  expect(screen.getByRole("dialog", { hidden: true, name: "New item for Alpha" })).toBeTruthy();
});

test("the New chat title is followed by the Mac shortcut with Shift", () => {
  platform.mac = true;
  expect(hint({ talk: true })).toBe("⇧⌘N");
});

test("off a Mac the shortcuts are written with Ctrl", () => {
  platform.mac = false;
  expect(hint({})).toBe("Ctrl+N");
});

test("off a Mac a chat's shortcut is Ctrl+Shift+N", () => {
  platform.mac = false;
  expect(hint({ talk: true })).toBe("Ctrl+Shift+N");
});

test("a chat about a pull request or brief shows no shortcut, as the keys do not open it", () => {
  platform.mac = true;
  expect(hint({ talk: true, subject: "#600 feat: pulse red" })).toBeUndefined();
});
