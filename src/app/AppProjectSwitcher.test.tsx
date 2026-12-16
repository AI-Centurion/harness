import { beforeEach, expect, test, vi } from "vitest";
import { fireEvent, render, screen, waitFor } from "@testing-library/react";
import App from "../App";
import { phoneLayout } from "../util";
import { GUEST_ME } from "../mock/shared";
import { project, serve, select, stored, chatsFor, THREE } from "./App.helpers";

beforeEach(() => {
  // jsdom has no ResizeObserver, which a terminal uses.
  vi.stubGlobal("ResizeObserver", class { observe() {} disconnect() {} });
  HTMLDialogElement.prototype.showModal = function () {
    this.open = true;
  };
  HTMLDialogElement.prototype.close = function () {
    this.open = false;
    this.dispatchEvent(new Event("close"));
  };
});

// Both modifiers, so the test holds on a Mac (Cmd) and elsewhere (Ctrl).
const press = (init: KeyboardEventInit = {}) => fireEvent.keyDown(document.body, { key: "t", metaKey: true, ctrlKey: true, ...init });
const switcher = () => document.querySelector("dialog.switcher");

test("Cmd/Ctrl+T opens the switcher, and Enter on a typed name opens that project", async () => {
  select("p1");
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  await waitFor(() => expect(stored().project).toBe("p1"));
  expect(switcher()).toBeNull();
  press();
  expect(switcher()).not.toBeNull();
  fireEvent.change(screen.getByLabelText("Project name"), { target: { value: "gam" } });
  fireEvent.keyDown(screen.getByLabelText("Project name"), { key: "Enter" });
  await waitFor(() => expect(stored().project).toBe("p3"));
  expect(switcher()).toBeNull();
});

test("Enter right away goes to another project, not the open one", async () => {
  select("p1");
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  press();
  fireEvent.keyDown(screen.getByLabelText("Project name"), { key: "Enter" });
  await waitFor(() => expect(stored().project).toBe("p2"));
});

test("the shortcut with Shift or Alt, or another key, opens nothing", async () => {
  serve({ projects: THREE });
  render(<App />);
  await screen.findAllByText("Alpha");
  press({ shiftKey: true });
  press({ altKey: true });
  press({ key: "y" });
  expect(switcher()).toBeNull();
});

test("a guest has no switcher", async () => {
  select("p3");
  serve({ projects: THREE, me: GUEST_ME, shared: chatsFor(GUEST_ME) });
  const { container } = render(<App />);
  await waitFor(() => expect(container.querySelector(".app.guest")).not.toBeNull());
  press();
  expect(switcher()).toBeNull();
});

test("while setup holds the window there is no switcher", async () => {
  serve({ projects: [project("p1", "Alpha")], more: { setup_check: () => ({ items: [{ found: false }] }) } });
  render(<App />);
  await waitFor(() => expect(document.querySelector(".setup, [class*=setup]")).not.toBeNull());
  press();
  expect(switcher()).toBeNull();
});

test("on the phone picking a project closes the navigation drawer", async () => {
  const desktop = phoneLayout.matches;
  Object.defineProperty(phoneLayout, "matches", { value: true, configurable: true });
  try {
    select("p1");
    serve({ projects: THREE });
    const { container } = render(<App />);
    fireEvent.click(await screen.findByRole("button", { name: "Projects and sessions" }));
    expect(container.querySelector(".app.nav-open")).not.toBeNull();
    press();
    fireEvent.keyDown(screen.getByLabelText("Project name"), { key: "Enter" });
    await waitFor(() => expect(container.querySelector(".app.nav-open")).toBeNull());
    expect(stored().project).toBe("p2");
  } finally {
    Object.defineProperty(phoneLayout, "matches", { value: desktop, configurable: true });
  }
});
