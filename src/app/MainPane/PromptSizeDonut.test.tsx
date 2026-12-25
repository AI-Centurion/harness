// The project bar's donut: a new worker's starting prompt size, its colour by size, and the list of its sources.
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../../transport";

vi.mock("../../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(async () => null) }));
import { PromptSizeDonut } from "./PromptSizeDonut";
import { formatSize, KB, promptSizeLevel, ringLines, type PromptSource } from "./promptSize";

const answer = (sources: PromptSource[]) => vi.mocked(transport.invoke).mockImplementation(async (cmd) => (cmd === "prompt_size" ? sources : null));

test("sizes are in KB of 1024 bytes, and the colour turns amber at 20 KB and red at 40 KB", () => {
  expect([formatSize(512), formatSize(1536), formatSize(2 * KB), formatSize(16 * KB + 300)]).toEqual(["512 B", "1.5 KB", "2 KB", "16 KB"]);
  expect([20 * KB - 1, 20 * KB, 40 * KB - 1, 40 * KB].map(promptSizeLevel)).toEqual(["green", "amber", "amber", "red"]);
  expect([ringLines(9999), ringLines(12_345)]).toEqual(["9999", "12k"]);
});

test("shows the total lines in the ring, the size beside it, and each source in the list", async () => {
  answer([source("billing-api/CLAUDE.md", 32 * KB, 1200), source("Worker instructions", 9 * KB, 96)]);
  const { container } = render(<PromptSizeDonut projectId="api" production={false} />);
  const ring = await screen.findByRole("button", { name: "Starting prompt of a new worker: 41 KB, 1,296 lines" });
  expect(ring.querySelector("text")!.textContent).toBe("1296");
  expect(container.querySelector(".prompt-size")!.classList).toContain("red");
  expect(transport.invoke).toHaveBeenCalledWith("prompt_size", expect.objectContaining({ id: "api" }));
  const rows = [...container.querySelectorAll("tbody tr")].map((r) => r.textContent);
  expect(rows).toEqual(["billing-api/CLAUDE.md32 KB1,200", "Worker instructions9 KB96"]);
});

test("shows nothing until the first answer", async () => {
  vi.mocked(transport.invoke).mockImplementation(() => new Promise(() => {}));
  const { container } = render(<PromptSizeDonut projectId="harness" production />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", expect.anything()));
  expect(container.innerHTML).toBe("");
});

function source(name: string, bytes: number, lines: number): PromptSource {
  return { name, bytes, lines };
}
