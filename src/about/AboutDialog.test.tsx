import { fireEvent, screen } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { backend, calls, fail, button, about, openAbout } from "./about.helpers";

// isRemote is read through a getter so each test can switch between the Mac and the phone.
const env = vi.hoisted(() => ({ remote: false, reachable: true }));

vi.mock("../transport", () => ({
  get isRemote() {
    return env.remote;
  },
  invoke: vi.fn(),
  poll: vi.fn(),
  checkConnection: vi.fn(async () => {}),
  connection: { reachable: () => env.reachable },
}));

beforeEach(() => {
  env.remote = false;
  env.reachable = true;
});

test("opens modal with Close focused, and loads the release history", async () => {
  backend({ release_history: () => new Promise(() => {}) });
  await openAbout();
  expect(about().open).toBe(true);
  expect(document.activeElement).toBe(button("Close"));
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Harness 1.0.0");
  expect(screen.getByText("Loading release notes…")).toBeTruthy();
  expect(calls("release_history")).toEqual([["release_history"]]);
});

test("the GitHub link opens the repository in the browser", async () => {
  backend({ release_history: () => new Promise(() => {}), open_url: () => undefined });
  await openAbout();
  fireEvent.click(screen.getByRole("link", { name: "Harness on GitHub" }));
  expect(calls("open_url")).toEqual([["open_url", { url: "https://github.com/codeallthethingz/harness-harness" }]]);
});

test("a failed load says why", async () => {
  backend({ release_history: fail("rate limited") });
  await openAbout();
  expect(await screen.findByText("Could not load the release notes: rate limited")).toBeTruthy();
});

test("releases with no items are left out, which can leave none", async () => {
  backend({ release_history: () => ({ seen: null, notes: [{ version: "0.3.0", items: [] }] }) });
  await openAbout();
  expect(await screen.findByText("No release notes yet.")).toBeTruthy();
  expect(screen.queryByText("New since you last looked")).toBeNull();
});

test("lists each release with features, then fixes, then chores, and flags breaking changes", async () => {
  const items = ["chore: tidy", "fix: crash", "feat: thing", "no prefix here"].map((text) => ({ text }));
  backend({
    release_history: () => ({
      seen: null,
      notes: [
        { version: "1.0.0", items },
        { version: "0.9.0", items: [{ text: "feat(api)!: renamed" }] },
        { version: "0.8.0", items: [{ text: "fix: x" }, { text: "docs: BREAKING CHANGE noted" }] },
      ],
    }),
  });
  await openAbout();
  const row = await screen.findByRole("region", { name: "Version 1.0.*" });
  expect([...row.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurething", "Bug fixcrash", "Choretidy"]);
  expect(row.querySelector(".release-versions")!.textContent).toBe("1.0.*");
  const breaking = (v: string) => screen.getByRole("region", { name: `Version ${v}` }).querySelectorAll(".release-versions a");
  expect([...breaking("0.9.*")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([
    ["0.9.*", "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.9.0"],
    ["Breaking changes", "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.9.0"],
  ]);
  expect(breaking("0.8.*")).toHaveLength(2);
});

test("patch releases of one minor version make one X.Y.* row with all their items, linked to the newest patch", async () => {
  backend({
    release_history: () => ({
      seen: null,
      notes: [
        { version: "0.123.2", items: [{ text: "fix: second" }] },
        { version: "0.123.1", items: [{ text: "feat: first" }, { text: "chore!: gone" }] },
        { version: "0.122.0", items: [{ text: "feat: older" }] },
      ],
    }),
  });
  await openAbout();
  await screen.findByRole("region", { name: "Version 0.123.*" });
  const rows = [...about().querySelectorAll("section.release-row")];
  expect(rows.map((s) => s.getAttribute("aria-label"))).toEqual(["Version 0.123.*", "Version 0.122.*"]);
  const row = rows[0];
  expect([...row.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurefirst", "Bug fixsecond", "Choregone"]);
  const tag = "https://github.com/codeallthethingz/harness-harness/releases/tag/v0.123.2";
  expect([...row.querySelectorAll(".release-versions a")].map((a) => [a.textContent, a.getAttribute("href")])).toEqual([
    ["0.123.*", tag],
    ["Breaking changes", tag],
  ]);
});

test("releases since the last one seen are gathered above, and left out below", async () => {
  backend({
    release_history: () => ({
      seen: "0.8.0",
      notes: [
        { version: "1.1.0", items: [{ text: "feat: future" }] },
        { version: "1.0.0", items: [{ text: "feat: now" }] },
        { version: "0.9.0", items: [{ text: "fix: between" }] },
        { version: "0.8.0", items: [{ text: "fix: seen" }] },
      ],
    }),
  });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0skipped 0.9.0");
  expect([...since.querySelectorAll("li")].map((li) => li.textContent)).toEqual(["Featurenow", "Bug fixbetween"]);
  const below = [...about().querySelectorAll("section.release-row")].map((s) => s.getAttribute("aria-label"));
  expect(below).toEqual(["Version 1.1.*", "Version 0.8.*"]);
});

test("more than one skipped release is listed with commas", async () => {
  backend({
    release_history: () => ({
      seen: "0.7.0",
      notes: [
        { version: "1.0.0", items: [{ text: "feat: now" }] },
        { version: "0.9.0", items: [{ text: "fix: a" }] },
        { version: "0.8.0", items: [{ text: "fix: b" }] },
      ],
    }),
  });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0skipped 0.9.0, 0.8.0");
  expect(screen.getByText("No release notes yet.")).toBeTruthy();
});

test("a seen version with only the running release lists no skipped ones", async () => {
  backend({ release_history: () => ({ seen: "0.9", notes: [{ version: "1.0.0", items: [{ text: "feat: now" }] }] }) });
  await openAbout();
  const since = await screen.findByRole("region", { name: "New since you last looked" });
  expect(since.querySelector(".release-versions")!.textContent).toBe("1.0.0");
});

test("a change from a fork links its contributor's GitHub profile", async () => {
  backend({
    release_history: () => ({ seen: null, notes: [{ version: "1.0.0", items: [{ text: "feat: dark mode", contributor: "some-one" }, { text: "fix: crash" }] }] }),
    open_url: () => undefined,
  });
  await openAbout();
  const link = await screen.findByRole("link", { name: "by @some-one" });
  expect(link.getAttribute("href")).toBe("https://github.com/some-one");
  expect(screen.getAllByRole("link", { name: /^by @/ })).toHaveLength(1);
  fireEvent.click(link);
  expect(calls("open_url")).toEqual([["open_url", { url: "https://github.com/some-one" }]]);
});
