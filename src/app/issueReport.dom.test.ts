// The version line's plus button: the conversation it starts opens in its project, and a failure shows as the queue error.
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn() }));
import { makeItem } from "../mock/fixtures";
import type { QueueItem } from "../util";
import { issueReport } from "./issueReport";
import { showConversation } from "./showConversation";

function deps() {
  let queue: QueueItem[] = [];
  const d = {
    load: vi.fn(),
    briefNext: { current: null as number | null },
    setAllQueue: vi.fn((f) => void (queue = f(queue))),
    setSelectedId: vi.fn(),
    setView: vi.fn(),
    setBriefId: vi.fn(),
    setShowBrief: vi.fn(),
    setQueueError: vi.fn(),
    closeNav: vi.fn(),
  };
  return { d, queue: () => queue };
}

test("the issue report opens in the System project as the next brief", async () => {
  const item = makeItem({ id: 7, project_id: "system", state: "talking", role: "issue-report" });
  vi.mocked(transport.invoke).mockResolvedValueOnce(item);
  const { d, queue } = deps();
  await issueReport(d)();
  expect(transport.invoke).toHaveBeenCalledWith("start_issue_report");
  expect(queue()).toEqual([item]);
  expect(d.load).toHaveBeenCalledWith(true);
  expect(d.briefNext.current).toBe(7);
  expect(d.setSelectedId).toHaveBeenCalledWith("system");
  expect(d.setBriefId).toHaveBeenCalledWith(7);
  expect(d.setShowBrief).toHaveBeenCalledWith(false);
  expect(d.setView).toHaveBeenCalledWith(null);
  expect(d.closeNav).toHaveBeenCalled();
});

test("a failed start shows as the queue error and opens nothing", async () => {
  vi.mocked(transport.invoke).mockRejectedValueOnce("No account is free.");
  const { d } = deps();
  await issueReport(d)();
  expect(d.setQueueError).toHaveBeenCalledWith("No account is free.");
  expect(d.setSelectedId).not.toHaveBeenCalled();
});

test("a conversation already in the queue is opened, not added again", async () => {
  const item = makeItem({ id: 8, project_id: "harness", state: "talking" });
  const { d, queue } = deps();
  d.setAllQueue((w: QueueItem[]) => [...w, item]);
  await showConversation(d, item);
  expect(queue()).toEqual([item]);
  expect(d.setBriefId).toHaveBeenCalledWith(8);
});
