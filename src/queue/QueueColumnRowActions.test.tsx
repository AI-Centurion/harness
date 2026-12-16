import { fireEvent, screen } from "@testing-library/react";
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
  expect(li(4).querySelector(".queue-title")!.textContent).toBe("🤖Do the thing");
});

test("a 🔥 before the title marks only the items the triager judged safe to merge by themselves", () => {
  const { rerender } = show({
    items: [item({ id: 1, automerge: true, automerge_reason: "Pure function with tests" }), item({ id: 2, automerge: true }), item({ id: 3 })],
  });
  const flame = (id: number) => li(id).querySelector<HTMLElement>(".automerge");
  expect(flame(1)!.title).toBe("Pure function with tests");
  expect(flame(1)!.getAttribute("aria-label")).toBe("Auto-mergeable");
  expect(li(1).querySelector(".queue-title")!.textContent).toBe("🔥Do the thing");
  expect(flame(2)!.title).toBe("Safe to merge automatically after deklonk");
  expect(flame(3)).toBeNull();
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
  expect(row.querySelector(".queue-state")!.textContent).toBe("T11 Triage failed");
  expect(row.querySelector("p.error")!.textContent).toBe("Bad brief");
  fireEvent.click(btn("Retry", row));
  expect(p.call).toHaveBeenLastCalledWith("retry_queue_item", { id: 11 });
  fireEvent.click(btn("Delete", row));
  expect(p.onDelete).toHaveBeenLastCalledWith(f);
  expect(li(12).querySelector("p.error")).toBeNull();
  expect(btn("Retry", li(12))).toBeTruthy();
});

test("a proposed item is added or discarded", () => {
  const { p } = show({ items: [item({ id: 13, state: "proposed" })] });
  const row = li(13);
  expect(row.className).toBe("queue-item proposed");
  expect(row.querySelector(".queue-state")!.textContent).toBe("T13 Proposed");
  fireEvent.click(btn("Add", row));
  expect(p.call).toHaveBeenLastCalledWith("confirm_queue_item", { id: 13 });
  fireEvent.click(btn("Discard", row));
  expect(p.call).toHaveBeenLastCalledWith("delete_queue_item", { id: 13 });
});

test("failed and stopped work retries or deletes; only failed work shows its error", () => {
  const wf = item({ id: 14, state: "work_failed", error: "Crashed" });
  const st = item({ id: 15, state: "stopped", error: "Old" });
  const { p } = show({ items: [wf, st, item({ id: 16, state: "work_failed" })] });
  expect(li(14).querySelector(".queue-state")!.textContent).toBe("T14 Work failed");
  expect(li(14).querySelector("p.error")!.textContent).toBe("Crashed");
  expect(li(15).querySelector(".queue-state")!.textContent).toBe("T15 Stopped");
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

test("a desktop row has no move buttons", () => {
  show({ items: [item({ id: 33 })] });
  expect(screen.queryByRole("button", { name: "Move to top" })).toBeNull();
});
