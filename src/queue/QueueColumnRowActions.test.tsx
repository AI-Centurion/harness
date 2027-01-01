import { fireEvent } from "@testing-library/react";
import { invoke } from "@tauri-apps/api/core";
import { expect, test, vi } from "vitest";
import { item, show, settle, li, btn } from "./QueueColumn.helpers";

test("a robot marks items Fable added and pull requests the judge lets merge", async () => {
  vi.mocked(invoke).mockImplementation(async (cmd: string) =>
    cmd === "pr_verdicts"
      ? [
          { folder: "/r", number: 1, head: "h", yes: true, reason: "small" },
          { folder: "/r", number: 2, head: "h", yes: false, reason: "no" },
          { folder: "/other", number: 3, head: "h", yes: true, reason: "x" },
        ]
      : undefined,
  );
  show({
    items: [
      item({ id: 1, state: "review", pr_number: 1, pr_folder: "/r", added_by: "cleanup" }),
      item({ id: 2, state: "review", pr_number: 2, pr_folder: "/r" }),
      item({ id: 3, state: "review", pr_number: 3, pr_folder: "/r" }),
      item({ id: 4, state: "review", pr_number: 1, pr_folder: "/r" }),
      item({ id: 5, added_by: "cleanup" }),
    ],
  });
  await settle();
  const robot = (id: number) => li(id).querySelector<HTMLElement>(".queue-title .robot-head");
  expect(robot(1)!.title).toBe("Added by Fable. Would merge by itself: small");
  expect(robot(2)).toBeNull();
  expect(robot(3)).toBeNull();
  expect(robot(4)!.title).toBe("Would merge by itself: small");
  expect(robot(5)!.title).toBe("Added by Fable");
  expect(li(4).querySelector(".queue-title")!.textContent).toBe("T4 🤖Do the thing");
});

test("a 🔥 before the title marks the items whose pull request merges without the user, and says why", () => {
  const { rerender } = show({
    items: [
      item({ id: 1, automerge: true, automerge_reason: "Pure function with tests", merge_without_user_reason: "automerge" }),
      item({ id: 2, automerge: true, merge_without_user_reason: "automerge" }),
      item({ id: 3 }),
      item({ id: 4, kind: "deklonk", merge_without_user_reason: "code_quality" }),
      item({ id: 5, merge_without_user_reason: "harness_wait", pr_merged: true }),
      item({ id: 6, merge_without_user_reason: "github_auto_merge" }),
    ],
  });
  const flame = (id: number) => li(id).querySelector<HTMLElement>(".automerge");
  expect(flame(1)!.title).toBe("Automerge is on: Pure function with tests");
  expect(flame(1)!.getAttribute("aria-label")).toBe("Merges by itself: automerge on");
  expect(li(1).querySelector(".queue-title")!.textContent).toBe("T1 🔥Do the thing");
  expect(flame(2)!.title).toBe("Automerge is on: safe to merge automatically after deklonk");
  expect(flame(3)).toBeNull();
  expect(flame(4)!.getAttribute("aria-label")).toBe("Merges by itself: code quality ticket");
  expect(flame(4)!.title).toBe("Code quality ticket: Harness merges its pull request once the checks pass.");
  expect(flame(5)!.getAttribute("aria-label")).toBe("Merges by itself: merge pressed");
  expect(flame(5)!.title).toBe("You pressed merge: Harness merges the pull request once its checks pass.");
  expect(flame(6)!.getAttribute("aria-label")).toBe("Merges by itself: GitHub auto-merge");
  // The grid's tiles show it too.
  rerender({ phone: true });
  expect(li(1).textContent).toBe("T1 🔥Do the thing");
  expect(flame(3)).toBeNull();
});

test("a failed triage shows why and retries or deletes", () => {
  const f = item({ id: 11, state: "failed", error: "Bad brief" });
  const { p } = show({ items: [f, item({ id: 12, state: "failed" })] });
  const row = li(11);
  expect(row.className).toBe("queue-item failed movable");
  expect(row.querySelector(".queue-state")!.textContent).toBe("Triage failed");
  expect(row.querySelector("p.error")!.textContent).toBe("Bad brief");
  fireEvent.click(btn("Retry", row));
  expect(p.call).toHaveBeenLastCalledWith("retry_queue_item", { id: 11 });
  fireEvent.click(btn("Delete", row));
  expect(p.onDelete).toHaveBeenLastCalledWith(f);
  expect(li(12).querySelector("p.error")).toBeNull();
  expect(btn("Retry", li(12))).toBeTruthy();
});

test("a queued ticket a bundle's worker left out shows why, with no buttons", () => {
  show({ items: [item({ id: 17, state: "queued", error: "The bundle's worker could not do it" }), item({ id: 18, state: "queued" })] });
  expect(li(17).querySelector("p.error")!.textContent).toBe("The bundle's worker could not do it");
  expect(li(18).querySelector("p.error")).toBeNull();
});

test("failed and stopped work retries or deletes; only failed work shows its error", () => {
  const wf = item({ id: 14, state: "work_failed", error: "Crashed" });
  const st = item({ id: 15, state: "stopped", error: "Old" });
  const { p } = show({ items: [wf, st, item({ id: 16, state: "work_failed" })] });
  expect(li(14).querySelector(".queue-state")!.textContent).toBe("Work failed");
  expect(li(14).querySelector("p.error")!.textContent).toBe("Crashed");
  expect(li(15).querySelector(".queue-state")!.textContent).toBe("Stopped");
  expect(li(15).querySelector("p.error")).toBeNull();
  expect(li(16).querySelector("p.error")).toBeNull();
  fireEvent.click(btn("Retry", li(14)));
  expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 14 });
  fireEvent.click(btn("Delete", li(15)));
  expect(p.onDelete).toHaveBeenLastCalledWith(st);
  fireEvent.click(btn("Retry", li(15)));
  expect(p.call).toHaveBeenLastCalledWith("retry_work", { id: 15 });
  expect(li(14).className).toBe("queue-item work_failed");
});
