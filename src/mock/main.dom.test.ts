import { beforeEach, expect, test, vi } from "vitest";

const { mockIPC } = vi.hoisted(() => ({ mockIPC: vi.fn() }));
vi.mock("@tauri-apps/api/mocks", () => ({ mockIPC }));
vi.mock("../main", () => ({}));

beforeEach(() => {
  vi.resetModules();
  localStorage.clear();
});

async function load(search: string) {
  history.replaceState(null, "", `/mock.html${search}`);
  await import("./main");
}

test("answers the app's commands from the address's scenario and opens on its project", async () => {
  await load("?scenario=busy-queue");
  expect(mockIPC).toHaveBeenCalledWith(expect.any(Function), { shouldMockEvents: true });
  expect(await mockIPC.mock.calls[0][0]("list_projects")).toHaveLength(5);
  expect(JSON.parse(localStorage.getItem("selection")!)).toEqual({ project: "harness", view: { session: "project" } });
});

test("opens on no project when the scenario selects none", async () => {
  await load("?scenario=empty");
  expect(JSON.parse(localStorage.getItem("selection")!)).toEqual({ project: null, view: null });
});
