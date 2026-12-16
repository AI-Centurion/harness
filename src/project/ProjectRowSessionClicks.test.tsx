import { fireEvent, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import { type Row, type View } from "../util";
import { backend, n, phone, project, session, row, settle } from "./ProjectRow.helpers";

test("clicking a session row shows it and focuses the message box", async () => {
  const raf = vi.spyOn(window, "requestAnimationFrame").mockImplementation((f) => (f(0), 0));
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: null });
  const box = document.createElement("div");
  box.className = "log-send";
  box.appendChild(document.createElement("textarea"));
  document.body.appendChild(box);
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  expect(raf).toHaveBeenCalled();
  expect(document.activeElement).toBe(box.querySelector("textarea"));
  box.remove();
  await settle();
});

test("clicking the shown, open session row hides its panel; the next view shows it again", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const view: View = { session: "a" };
  const r = row({ selected: true, rows, view });
  const line = () => document.querySelector(".row-line .line")!;
  expect(line().getAttribute("aria-expanded")).toBe("true");
  fireEvent.click(line());
  expect(r.onView).not.toHaveBeenCalled();
  expect(line().getAttribute("aria-expanded")).toBe("false");
  fireEvent.click(line());
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  r.rerender({ view: { session: "a" } });
  expect(line().getAttribute("aria-expanded")).toBe("true");
  await settle();
});

test("clicking the shown session row whose panel is not open shows it, and so does a shown row that is not selected", async () => {
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: false, rows, view: { session: "a" } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledTimes(1);
  r.rerender({ selected: true, view: { session: "a", pr: 2, cwd: `/t${n}/r` } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledTimes(2);
  await settle();
});

test("on the phone, a tap on the shown, open session row goes to its pane", async () => {
  phone(true);
  const raf = vi.spyOn(window, "requestAnimationFrame");
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [`/t${n}/r`] }];
  const r = row({ selected: true, rows, view: { session: "a" } });
  fireEvent.click(document.querySelector(".row-line .line")!);
  expect(r.onView).toHaveBeenCalledWith({ session: "a" });
  expect(document.querySelector(".row-line .line")!.getAttribute("aria-expanded")).toBe("true");
  expect(raf).not.toHaveBeenCalled();
  await settle();
});

test("the project's own row puts its lists under the name, with no line of its own", async () => {
  const rows: Row[] = [{ key: "p", project: true, tmux: null, cwds: [`/t${n}/r`] }];
  row({ selected: true, rows });
  await settle();
  expect(document.querySelector(".row-line")).toBeNull();
  expect(document.querySelector(".sessions > li")).toBeTruthy();
  expect(document.querySelector(".sessions > li")!.textContent).not.toBe("");
});

test("a session row's pull requests follow the project's Dependabot switch for its folder", async () => {
  const cwd = `/t${n}/r`;
  const pr = (number: number, dependabot: boolean) => ({
    number,
    title: `Title ${number}`,
    headRefName: `b${number}`,
    baseRefName: "main",
    url: "",
    state: "OPEN",
    checks: { state: "none", failing: [] },
    involved: false,
    dependabot,
  });
  backend({ pull_requests: () => [pr(1, true), pr(2, false)] });
  const rows: Row[] = [{ key: "a", session: session(), tmux: null, cwds: [cwd] }];
  row({ selected: true, rows, view: { session: "a" }, worktreePrsOnly: true, project: project({ dependabot_overrides: { [cwd]: true } }) });
  await screen.findByText("#1 b1");
  expect(screen.queryByText("#2 b2")).toBeNull();
});
