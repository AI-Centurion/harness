import { expect, test } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import App from "../App";
import { GUEST_ME } from "../mock/shared";
import { project, serve, select, rowOf } from "./App.helpers";

test("the default right-click menu is blocked, but a project row still opens its own", async () => {
  serve({ projects: [project("p1", "Alpha")] });
  render(<App />);
  await screen.findAllByText("Alpha");
  expect(fireEvent.contextMenu(document.body)).toBe(false);
  fireEvent.contextMenu(rowOf("Alpha"));
  expect(screen.getByRole("menu").getAttribute("aria-label")).toBe("Actions for Alpha");
});

test("someone invited to read sees the banner, and the window marked read-only with the chip in the project's bar", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")], me: GUEST_ME });
  const { container } = render(<App />);
  await screen.findByText(/You're viewing Will's Harness on wills-mbp/);
  expect(container.querySelector(".app")!.classList.contains("read-only")).toBe(true);
  expect(await screen.findByText("Read only", { selector: ".read-only-chip" })).toBeTruthy();
});

test("the owner's window has no banner and is not marked read-only", async () => {
  select("p1");
  serve({ projects: [project("p1", "Alpha")] });
  const { container } = render(<App />);
  await screen.findAllByText("Alpha");
  expect(container.querySelector(".app")!.classList.contains("read-only")).toBe(false);
  expect(container.querySelector(".read-only-banner")).toBeNull();
  expect(container.querySelector(".read-only-chip")).toBeNull();
});
