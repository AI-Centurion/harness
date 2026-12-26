// The Raw prompt tab's donut: the size of what an agent started with, its colour by size, and the list of its sources.
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(async () => null) }));
import { PromptSizeDonut } from "./PromptSizeDonut";
import { promptSizeLevel, ringLines, type PromptSource } from "./promptSize";

const answer = (sources: PromptSource[], saved = true) => vi.mocked(transport.invoke).mockImplementation(async (cmd: string) => (cmd === "prompt_size" ? { sources, saved } : null));

test("the colour turns amber at 20,000 characters and red at 40,000", () => {
  expect([19_999, 20_000, 39_999, 40_000].map(promptSizeLevel)).toEqual(["green", "amber", "amber", "red"]);
  expect([ringLines(9999), ringLines(10_000), ringLines(12_345)]).toEqual(["9999", "10k", "12k"]);
});

test("shows the total lines in the ring, the characters beside it, and each source in the list", async () => {
  answer([source("billing-api/CLAUDE.md", 32_000, 1200), source("Worker instructions", 9_000, 96)]);
  const { container } = render(<PromptSizeDonut itemId={7} />);
  const ring = await screen.findByRole("button", { name: "Starting prompt: 41,000 characters, 1,296 lines" });
  expect(ring.querySelector("text")!.textContent).toBe("1296");
  expect(container.querySelector(".prompt-size-total")!.textContent).toBe("41,000");
  expect(container.querySelector(".prompt-size")!.classList).toContain("red");
  expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 7 });
  const rows = [...container.querySelectorAll("tbody tr")].map((r) => r.textContent);
  expect(rows).toEqual(["billing-api/CLAUDE.md32,0001,200", "Worker instructions9,00096"]);
});

test("says when the sources were counted from the files as they are now", async () => {
  answer([source("Rules file", 100, 2)], false);
  const { container } = render(<PromptSizeDonut itemId={7} />);
  await screen.findByRole("button", { name: "Starting prompt: 100 characters, 2 lines, counted from the files as they are now" });
  // A quarter of one percent still shows in the ring.
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("0.25 99.75");
  expect(container.querySelector("#prompt-size-list")!.getAttribute("tabindex")).toBe("0");
});

test("shows nothing until the answer", async () => {
  vi.mocked(transport.invoke).mockImplementation(() => new Promise(() => {}));
  const { container } = render(<PromptSizeDonut itemId={7} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", expect.anything()));
  expect(container.innerHTML).toBe("");
});

test("shows nothing for an answer that fails, after another item's size", async () => {
  answer([source("Rules file", 100, 2)]);
  const { container, rerender } = render(<PromptSizeDonut itemId={7} />);
  await screen.findByRole("button", { name: "Starting prompt: 100 characters, 2 lines" });
  vi.mocked(transport.invoke).mockImplementation(async () => {
    throw "This queue item no longer exists.";
  });
  rerender(<PromptSizeDonut itemId={8} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 8 }));
  await vi.waitFor(() => expect(container.innerHTML).toBe(""));
});

test("shows nothing for an answer without sources, and an empty ring for no characters", async () => {
  vi.mocked(transport.invoke).mockImplementation(async () => ({ saved: true }));
  const { container, unmount } = render(<PromptSizeDonut itemId={7} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 7 }));
  expect(container.innerHTML).toBe("");
  unmount();
  answer([]);
  const empty = render(<PromptSizeDonut itemId={9} />);
  const ring = await screen.findByRole("button", { name: "Starting prompt: 0 characters, 0 lines" });
  expect(ring.querySelectorAll("circle")).toHaveLength(1);
  expect(empty.container.querySelector(".prompt-size")!.classList).toContain("green");
});

test("fills the ring by the share of 40,000 characters, and no further", async () => {
  answer([source("Rules file", 10_000, 2)]);
  const { container, unmount } = render(<PromptSizeDonut itemId={7} />);
  await screen.findByRole("button", { name: "Starting prompt: 10,000 characters, 2 lines" });
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("25 75");
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dashoffset")).toBe("25");
  expect(container.querySelector("tfoot")!.textContent).toBe("Total10,0002");
  expect(container.querySelector("strong")!.textContent).toBe("What this agent started with");
  expect(container.querySelector(".prompt-size-list p")).toBeNull();
  unmount();
  answer([source("Rules file", 50_000, 2)], false);
  const full = render(<PromptSizeDonut itemId={8} />);
  await screen.findByRole("button", { name: /^Starting prompt: 50,000 characters/ });
  expect(full.container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("100 0");
  expect(full.container.querySelector(".prompt-size-list p")!.textContent).toBe("This agent started before Harness saved what it starts with, so these are the files as they are now.");
});

function source(name: string, characters: number, lines: number): PromptSource {
  return { name, characters, lines };
}
