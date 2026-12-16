import { fireEvent, screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, brief } from "./queue.helpers";

test("an item waiting on checks or review links its pull request; one without a pull request, or in another state, does not", async () => {
  const pr = { pr_number: 12, pr_folder: "/src/x", pr_url: "https://github.com/a/b/pull/12" };
  const { p, rerender } = await brief({ item: item({ state: "checks", ...pr }) });
  fireEvent.click(screen.getByRole("link", { name: "Pull request #12" }));
  expect(p.onPr).toHaveBeenCalledWith(12, "/src/x");
  await rerender({ item: item({ state: "review", ...pr }) });
  expect(screen.getByRole("link", { name: "Pull request #12" })).toBeTruthy();
  await rerender({ item: item({ state: "review" }) });
  expect(screen.queryByRole("link")).toBeNull();
  await rerender({ item: item({ state: "work_failed", ...pr }) });
  expect(screen.queryByRole("link")).toBeNull();
});

test("a failed item shows its error; an item in another state does not", async () => {
  const { container, rerender } = await brief({ item: item({ state: "failed", error: "No ticket" }) });
  expect(container.querySelector("p.error")!.textContent).toBe("No ticket");
  await rerender({ item: item({ state: "work_failed", error: "Crashed" }) });
  expect(container.querySelector("p.error")!.textContent).toBe("Crashed");
  await rerender({ item: item({ state: "work_failed" }) });
  expect(container.querySelector("p.error")).toBeNull();
  await rerender({ item: item({ state: "stopped", error: "Crashed" }) });
  expect(container.querySelector("p.error")).toBeNull();
});
