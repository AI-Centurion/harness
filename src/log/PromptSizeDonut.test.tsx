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
  expect([ringLines(9999), ringLines(12_345)]).toEqual(["9999", "12k"]);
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
  render(<PromptSizeDonut itemId={7} />);
  await screen.findByRole("button", { name: "Starting prompt: 100 characters, 2 lines, counted from the files as they are now" });
});

test("shows nothing until the answer", async () => {
  vi.mocked(transport.invoke).mockImplementation(() => new Promise(() => {}));
  const { container } = render(<PromptSizeDonut itemId={7} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", expect.anything()));
  expect(container.innerHTML).toBe("");
});

function source(name: string, characters: number, lines: number): PromptSource {
  return { name, characters, lines };
}
