import { screen } from "@testing-library/react";
import { expect, test } from "vitest";
import { item, backend, h3s, brief, stateLine } from "./queue.helpers";

test("a working or triaging item shows the full brief and no working strip", async () => {
  backend({ queue_brief: () => "The **plan**" });
  const { container, rerender } = await brief({ item: item({ state: "working", step: "Reading files" }) });
  expect(screen.getByRole("heading", { level: 2 }).textContent).toBe("Do the thing");
  expect(h3s()).toContain("Ticket");
  expect(container.querySelector(".brief strong")!.textContent).toBe("plan");
  expect(container.querySelector(".brief-working")).toBeNull();
  expect(container.textContent).not.toContain("Agent is working");
  expect(container.textContent).toContain("Do the thing");
  await rerender({ item: item({ state: "triaging" }) });
  expect(container.querySelector(".brief-working")).toBeNull();
  expect(container.textContent).not.toContain("Agent is working");
});

test("the state line names the state, the category and the overnight and paused marks", async () => {
  const { rerender } = await brief();
  expect(stateLine().className).toBe("queue-state queued");
  expect(stateLine().textContent).toBe("Queued");
  await rerender({ item: item({ category: "bug", overnight: true, paused: true }) });
  expect([...stateLine().querySelectorAll("span")].map((s) => [s.className, s.textContent])).toEqual([
    ["queue-kind kind-bug", "Bug"],
    ["queue-kind kind-overnight", "Overnight"],
    ["queue-kind kind-paused", "Paused"],
  ]);
  await rerender({ item: item({ state: "review", category: "chore" }) });
  expect(stateLine().className).toBe("queue-state review");
  expect(stateLine().textContent).toBe("Waiting to mergeChore");
});

test("a queued or held item shows its menus; other states do not", async () => {
  const { rerender } = await brief();
  expect(screen.getByRole("combobox", { name: "Model" })).toBeTruthy();
  await rerender({ item: item({ state: "hold" }) });
  expect(screen.getByRole("combobox", { name: "Persona" })).toBeTruthy();
  await rerender({ item: item({ state: "failed" }) });
  expect(screen.queryByRole("combobox", { name: "Model" })).toBeNull();
});

// --- ItemBadges, through BriefView ---
