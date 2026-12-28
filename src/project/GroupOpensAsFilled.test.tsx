import { render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { backend } from "./SessionPanel.helpers";
import { Group } from "./Group";
import { startFilling, type Project } from "../util";
import { NEW_PROJECT_MARK, replaceCollapsed } from "../util/collapsed";

let n = 0;
let project = "";
// The animation's end, which each test lets happen when it chooses.
let finish = () => {};
let cancelled = () => {};
const animate = vi.fn(() => ({ finished: new Promise<void>((resolve, reject) => ((finish = resolve), (cancelled = () => reject(new Error("cancelled"))))), cancel: vi.fn() }));

// The group Things of a new project of its own, shut, with `count` rows.
const things = (count: number) => (
  <Group project={project} text="Things" icon={<svg className="icon" />} fetches={0} busy={false} count={count}>
    <p>inside</p>
  </Group>
);

beforeEach(async () => {
  backend({ save_collapsed_groups: () => null });
  project = `filling${++n}`;
  await replaceCollapsed((list) => [...list, `${project}/Things`, `${project}/${NEW_PROJECT_MARK}`]);
  startFilling([{ id: project, project_contexts: [{ path: "/src/a" }] } as unknown as Project]);
  Element.prototype.animate = animate as unknown as typeof Element.prototype.animate;
});
afterEach(() => {
  vi.restoreAllMocks();
  delete (Element.prototype as { animate?: unknown }).animate;
});

test("a shut group of a filling project opens when its rows arrive, growing from nothing", async () => {
  const { rerender, container } = render(things(0));
  expect(screen.getByRole("button", { name: /^Things/, expanded: false })).toBeTruthy();
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  const holder = container.querySelector(".opened-as-filled") as HTMLElement;
  expect(holder.textContent).toBe("Thingsinside");
  expect(animate).toHaveBeenCalledWith([{ height: "0px", opacity: 0 }, { height: "0px", opacity: 1 }], { duration: 350, delay: 0, easing: "ease-out", fill: "backwards" });
  expect(holder.style.overflow).toBe("hidden");
  finish();
  await waitFor(() => expect(holder.style.overflow).toBe(""));
});

test("under reduced motion the group opens without growing", async () => {
  vi.spyOn(window, "matchMedia").mockImplementation((query) => ({ matches: query === "(prefers-reduced-motion: reduce)" }) as MediaQueryList);
  const { rerender } = render(things(0));
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  expect(animate).not.toHaveBeenCalled();
});

test("a group that opened more than a second ago does not grow again when it mounts anew", async () => {
  const { rerender, unmount } = render(things(0));
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  unmount();
  animate.mockClear();
  const now = Date.now();
  vi.spyOn(Date, "now").mockReturnValue(now + 1001);
  const { container } = render(things(3));
  expect(container.querySelector(".opened-as-filled")).toBeTruthy();
  expect(animate).not.toHaveBeenCalled();
});

test("a group of a project that is not filling stays shut when its rows arrive", async () => {
  project = `settled${n}`;
  await replaceCollapsed((list) => [...list, `${project}/Things`]);
  const { rerender } = render(things(0));
  rerender(things(3));
  await replaceCollapsed((list) => list);
  expect(screen.getByRole("button", { name: /^Things/, expanded: false })).toBeTruthy();
});

test("an opening cut short, as when the group unmounts, leaves the group hidden as it was", async () => {
  const { rerender, container } = render(things(0));
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  const holder = container.querySelector(".opened-as-filled") as HTMLElement;
  cancelled();
  await new Promise((r) => setTimeout(r, 0));
  expect(holder.style.overflow).toBe("hidden");
});

test("where the browser cannot animate, the group opens without growing", async () => {
  delete (Element.prototype as { animate?: unknown }).animate;
  const { rerender, container } = render(things(0));
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  expect((container.querySelector(".opened-as-filled") as HTMLElement).style.overflow).toBe("");
});

test("a group that opened exactly a second ago still grows when it mounts anew", async () => {
  const now = Date.now();
  vi.spyOn(Date, "now").mockReturnValue(now);
  const { rerender, unmount } = render(things(0));
  rerender(things(3));
  await screen.findByRole("button", { name: "Things", expanded: true });
  unmount();
  animate.mockClear();
  vi.spyOn(Date, "now").mockReturnValue(now + 1000);
  render(things(3));
  expect(animate).toHaveBeenCalledTimes(1);
});

test("a second group opening with the first starts growing 90 ms after it", async () => {
  await replaceCollapsed((list) => [...list, `${project}/Others`]);
  const group = (text: string, count: number) => (
    <Group key={text} project={project} text={text} icon={<svg className="icon" />} fetches={0} busy={false} count={count}>
      <p>inside</p>
    </Group>
  );
  const { rerender } = render([group("Things", 0), group("Others", 0)]);
  rerender([group("Things", 3), group("Others", 2)]);
  await screen.findByRole("button", { name: "Others", expanded: true });
  expect(animate.mock.calls.map((call) => (call as unknown as [unknown, { delay: number }])[1].delay)).toEqual([0, 90]);
});
