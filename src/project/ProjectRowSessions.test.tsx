import { fireEvent, screen } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { type Row } from "../util";
import { n, project, session, row, settle, ariaLabels } from "./ProjectRow.helpers";

test("usage bars show the project's share of each limit, capped at full", () => {
  row({ project: project({ usage: [0.5, 140] }) });
  const bars = document.querySelector(".usage-bars")!;
  const label = "Estimated use by this project: less than 1% of the Claude account's 5-hour limit and about 140% of its weekly limit";
  expect(bars.getAttribute("aria-label")).toBe(label);
  expect(bars.getAttribute("title")).toBe(label);
  expect([...bars.querySelectorAll("span")].map((s) => s.style.width)).toEqual(["0.5%", "100%"]);
});

test("a dragged row carries its drag class", () => {
  row({ dragClass: "dragging" });
  expect(document.querySelector("li.row")!.className).toBe("row dragging");
});

test("rows without a session are named for their folder or cloud session, and marked for why they do not run", () => {
  const rows: Row[] = [
    { key: "o", old: { path: `/t${n}/old-repo`, tmux_session: null }, tmux: null, cwds: [] },
    { key: "c", cloud: { path: `/t${n}/cloudy`, tmux_session: null }, tmux: null, cwds: [] },
    { key: "c2", cloud: { path: "", tmux_session: null }, tmux: null, cwds: [] },
    { key: "u", tmux: "t", cwds: [] },
    { key: "u2", tmux: null, cwds: [] },
  ];
  row({ selected: true, rows });
  const lines = [...document.querySelectorAll(".row-line")];
  expect(lines.map((l) => l.querySelector(".who")!.textContent)).toEqual(["old-repo", "cloudy (cloud)", "Cloud session", "Untitled session", "Untitled session"]);
  expect(lines.map((l) => l.querySelector(".ring")!.getAttribute("aria-label"))).toEqual(["Not running", "Cloud session", "Cloud session", "Starting", "Not running"]);
  expect(lines.map((l) => l.getAttribute("title"))).toEqual([`/t${n}/old-repo`, `/t${n}/cloudy`, null, null, null]);
  expect(lines.map((l) => !!l.querySelector(".copy-address"))).toEqual([true, false, false, false, false]);
  expect(lines.map((l) => l.querySelector(".line")!.getAttribute("aria-expanded"))).toEqual([null, null, null, null, null]);
  expect(document.querySelectorAll(".dot").length).toBe(0);
});

test("a session's own name wins over its folder's", () => {
  const rows: Row[] = [
    { key: "o", old: { path: `/t${n}/old-repo`, tmux_session: null }, session: session({ name: "Mine" }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "c", cloud: { path: `/t${n}/cloudy`, tmux_session: null }, session: session({ name: null }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "o2", old: { path: `/t${n}/plain`, tmux_session: null }, session: session({ name: null }), tmux: null, cwds: [`/t${n}/r`] },
  ];
  row({ selected: true, rows });
  expect([...document.querySelectorAll(".row-line .who")].map((e) => e.textContent)).toEqual(["Mine", "cloudy (cloud)", "plain"]);
  expect(document.querySelectorAll(".row-line .ring").length).toBe(0);
});

test("a session row shows its state, its asking and unread dots, and whether it is the one shown", async () => {
  const rows: Row[] = [
    { key: "a", session: session({ working: true, fable: true, asking: true }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "b", session: session({ name: "Other" }), tmux: null, cwds: [`/t${n}/r`] },
  ];
  row({ selected: true, rows, view: { session: "a" }, unread: new Set(["s\nb"]) });
  await settle();
  const [a, b] = [...document.querySelectorAll(".row-line .line")];
  expect(ariaLabels(a)).toEqual(["Waiting for you", "Working", "Fable"]);
  expect(a.getAttribute("aria-current")).toBe("true");
  expect(a.getAttribute("aria-expanded")).toBe("true");
  expect(ariaLabels(b)).toEqual(["Unread", "Ready"]);
  expect(b.getAttribute("aria-current")).toBeNull();
  expect(b.getAttribute("aria-expanded")).toBe("false");
});

test("a session row shows a button for each preview it left running, which opens it without showing the row", async () => {
  const rows: Row[] = [
    { key: "a", session: session({ previews: ["http://127.0.0.1:8767"] }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "b", session: session({ name: "Other" }), tmux: null, cwds: [`/t${n}/r`] },
    { key: "c", old: { path: `/t${n}/c`, tmux_session: null }, tmux: null, cwds: [] },
  ];
  const r = row({ selected: true, rows });
  await settle();
  const previews = [...document.querySelectorAll<HTMLButtonElement>(".row-line .preview")];
  expect(previews.map((b) => b.title)).toEqual(["Left running for you to look at: http://127.0.0.1:8767"]);
  fireEvent.click(screen.getByRole("button", { name: "Open http://127.0.0.1:8767" }));
  expect(vi.mocked(invoke).mock.calls.filter(([c]) => c === "open_url").map(([, a]) => a)).toEqual([{ url: "http://127.0.0.1:8767" }]);
  expect(r.onView).not.toHaveBeenCalled();
});

test("a session row is not the one shown while the view is on one of its pull requests, files or artifacts", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: { session: "a", pr: 1, cwd: `/t${n}/r` } });
  const line = () => document.querySelector(".row-line .line")!;
  expect(line().getAttribute("aria-current")).toBeNull();
  expect(line().getAttribute("aria-expanded")).toBe("true");
  r.rerender({ view: { session: "a", file: "/x.md" } });
  expect(line().getAttribute("aria-current")).toBeNull();
  r.rerender({ view: { session: "a", artifact: "x" } });
  expect(line().getAttribute("aria-current")).toBeNull();
  r.rerender({ view: { session: "a" }, selected: false });
  expect(line().getAttribute("aria-current")).toBe("true");
  expect(line().getAttribute("aria-expanded")).toBe("false");
  await settle();
});
