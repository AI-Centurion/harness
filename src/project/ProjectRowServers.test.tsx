import { act, fireEvent, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { makeServer } from "../mock/fixtures";
import { OWNER } from "../sharing";
import { project, row } from "./ProjectRow.helpers";

const SERVERS = [makeServer(1, "p", "site", "http://127.0.0.1:8767", { branch: "landing-page" }), makeServer(2, "p", "docs", "http://localhost:4321/", { running: false })];
const button = () => screen.queryByRole("button", { name: /servers? of Proj$/ });
const list = () => screen.queryByRole("dialog", { name: "Servers of Proj" });
const open = (servers = SERVERS, over = {}) => {
  const r = row({ project: project({ servers }), ...over });
  fireEvent.click(button()!);
  return r;
};

test("a project with no servers shows no server button", () => {
  row();
  expect(button()).toBeNull();
});

test("the server button counts the project's servers and opens their list, the first focused", () => {
  row({ project: project({ servers: SERVERS }) });
  const b = button()!;
  expect([b.getAttribute("aria-label"), b.title, b.textContent]).toEqual(["2 servers of Proj", "2 servers left running", "2"]);
  expect(b.getAttribute("aria-haspopup")).toBe("dialog");
  expect(b.getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(b);
  expect(b.getAttribute("aria-expanded")).toBe("true");
  const rows = [...list()!.querySelectorAll("li")].map((li) => [li.querySelector(".server-name")!.textContent, li.querySelector(".server-url")!.textContent]);
  expect(rows).toEqual([
    ["landing-page", "http://127.0.0.1:8767"],
    ["docs", "stopped"],
  ]);
  expect(document.activeElement).toBe(list()!.querySelector("button.server"));
});

test("one server is counted as one", () => {
  row({ project: project({ servers: SERVERS.slice(0, 1) }) });
  expect(button()!.title).toBe("1 server left running");
});

test("a server is titled by its branch, with its name in the hover text, or by its name when it has no branch", () => {
  open();
  const [site, docs] = list()!.querySelectorAll<HTMLButtonElement>("button.server");
  expect([site.querySelector(".server-name")!.textContent, site.title]).toEqual(["landing-page", "Open http://127.0.0.1:8767 (server site)"]);
  expect([docs.querySelector(".server-name")!.textContent, docs.title]).toEqual(["docs", "Its process has ended"]);
  expect(screen.getByRole("button", { name: "Delete landing-page" })).toBeTruthy();
});

test("a server's hover text leaves out its name when its branch has the same one", () => {
  open([makeServer(1, "p", "site", "http://127.0.0.1:8767", { branch: "site" })]);
  expect(list()!.querySelector<HTMLButtonElement>("button.server")!.title).toBe("Open http://127.0.0.1:8767");
});

test("a running server opens in the browser; a stopped one cannot be opened", () => {
  open();
  const [site, docs] = list()!.querySelectorAll<HTMLButtonElement>("button.server");
  expect([site.title, site.disabled]).toEqual(["Open http://127.0.0.1:8767 (server site)", false]);
  expect([docs.title, docs.disabled]).toEqual(["Its process has ended", true]);
  fireEvent.click(site);
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_url").map(([, a]) => a)).toEqual([{ url: "http://127.0.0.1:8767" }]);
});

test("a server on a GitHub runner says so, and its delete button stops it there", () => {
  open([makeServer(3, "p", "site", "http://site-p.localhost:49817/", { run_id: "r", runner_address: "http://localhost:5173/", host_name: "site-p" })]);
  expect(list()!.querySelector<HTMLButtonElement>("button.server")!.title).toBe("Open http://site-p.localhost:49817/, on a GitHub runner");
  expect(screen.getByRole("button", { name: "Delete site" }).title).toBe("Stop this server on its GitHub runner");
});

test("a device without Full access cannot open a server", () => {
  row({ project: project({ servers: SERVERS }) }, { ...OWNER, access: "read" });
  fireEvent.click(button()!);
  const site = list()!.querySelector<HTMLButtonElement>("button.server")!;
  expect([site.disabled, site.title]).toEqual([true, "Only a phone with Full access can open servers"]);
});

test("a server's delete button stops it, and the row shows the error when that fails", async () => {
  const r = open();
  r.onStopServer.mockResolvedValueOnce("no such process");
  const del = screen.getByRole("button", { name: "Delete docs" });
  expect(del.title).toBe("Stop this server and delete its folder");
  await act(async () => fireEvent.click(del));
  expect(r.onStopServer).toHaveBeenCalledWith(2);
  expect(screen.getByText("no such process")).toBeTruthy();
});

test("Escape and a click outside close the list and put focus back on the server button", () => {
  open();
  fireEvent.keyDown(list()!, { key: "ArrowDown" });
  expect(list()).not.toBeNull();
  fireEvent.keyDown(list()!, { key: "Escape" });
  expect(list()).toBeNull();
  expect(document.activeElement).toBe(button());
  fireEvent.click(button()!);
  fireEvent.click(document.querySelector(".menu-backdrop")!);
  expect(list()).toBeNull();
  expect(document.activeElement).toBe(button());
});

test("focus moving out of the list closes it; focus going nowhere, as when a deleted server's button leaves, does not", () => {
  open();
  const first = list()!.querySelector("button.server")!;
  fireEvent.blur(first, { relatedTarget: null });
  expect(list()).not.toBeNull();
  fireEvent.blur(first, { relatedTarget: list()!.querySelector("button.remove") });
  expect(list()).not.toBeNull();
  fireEvent.blur(first, { relatedTarget: document.body });
  expect(list()).toBeNull();
});

test("scrolling the sidebar closes the list", () => {
  open();
  fireEvent.scroll(document.querySelector(".sidebar")!);
  expect(list()).toBeNull();
});

test("a press on a server or its delete button keeps focus where it is, so the list stays open for the click", () => {
  open();
  // WebKit does not focus a pressed button: it moves focus to the sidebar, which would close the list.
  for (const b of list()!.querySelectorAll("button")) expect(fireEvent.mouseDown(b)).toBe(false);
  expect(list()).not.toBeNull();
});
