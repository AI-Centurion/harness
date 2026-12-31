// The Raw prompt tab's size of what an agent started with: loaded once, a ring and a character total in the tab, its
// colour by size, and the list of its sources in the tab's tooltip.
import { render, screen } from "@testing-library/react";
import { expect, test, vi } from "vitest";
import * as transport from "../transport";

vi.mock("../transport", async (original) => ({ ...(await original<typeof transport>()), invoke: vi.fn(async () => null) }));
import { usePromptSize } from "./PromptSizeDonut";
import type { TrimmedSize } from "./PromptSizeList";
import { RawPromptTab } from "./RawPromptTab";
import { promptSizeLevel, type PromptSource } from "./promptSize";

const answer = (sources: PromptSource[], saved = true) => vi.mocked(transport.invoke).mockImplementation(async (cmd: string) => (cmd === "prompt_size" ? { sources, saved } : null));

// The tab as LogView draws it: the size loaded for `itemId`.
function Tab({ itemId, title, trimmed = null }: { itemId: number; title?: string; trimmed?: TrimmedSize | null }) {
  return <RawPromptTab selected={false} disabled={false} title={title} onClick={() => {}} size={usePromptSize(itemId)} trimmed={trimmed} />;
}
const tab = () => screen.getByRole("tab", { name: "Raw prompt" });
const description = (t: HTMLElement) => document.getElementById(t.getAttribute("aria-describedby")!)!.textContent;

test("the colour turns amber at 20,000 characters and red at 40,000", () => {
  expect([19_999, 20_000, 39_999, 40_000].map(promptSizeLevel)).toEqual(["green", "amber", "amber", "red"]);
});

test("shows the characters in the tab, keeps its name, describes it by the figures, and lists each source", async () => {
  answer([source("billing-api/CLAUDE.md", 32_000, 1200), source("Worker instructions", 9_000, 96)]);
  const { container } = render(<Tab itemId={7} />);
  await vi.waitFor(() => expect(tab().querySelector(".prompt-size-total")?.textContent).toBe("41,000"));
  expect(description(tab())).toBe("Starting prompt: 41,000 characters, 1,296 lines");
  expect(tab().querySelector(".prompt-size")!.classList).toContain("red");
  expect(tab().querySelector(".prompt-size")!.getAttribute("aria-hidden")).toBe("true");
  expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 7 });
  // The tooltip is beside the tab, not in it.
  const list = screen.getByRole("tooltip");
  expect(tab().contains(list)).toBe(false);
  expect(list.getAttribute("tabindex")).toBe("0");
  const rows = [...container.querySelectorAll("tbody tr")].map((r) => r.textContent);
  expect(rows).toEqual(["billing-api/CLAUDE.md32,0001,200", "Worker instructions9,00096"]);
});

test("says when the sources were counted from the files as they are now", async () => {
  answer([source("Rules file", 100, 2)], false);
  const { container } = render(<Tab itemId={7} />);
  await vi.waitFor(() => expect(description(tab())).toBe("Starting prompt: 100 characters, 2 lines, counted from the files as they are now"));
  // A quarter of one percent still shows in the ring.
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("0.25 99.75");
});

test("shows the tab's name alone, with its own title, until the answer", async () => {
  vi.mocked(transport.invoke).mockImplementation(() => new Promise(() => {}));
  render(<Tab itemId={7} title="Close its terminal" />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", expect.anything()));
  expect(tab().textContent).toBe("Raw prompt");
  expect(tab().getAttribute("title")).toBe("Close its terminal");
  expect(tab().hasAttribute("aria-describedby")).toBe(false);
  expect(screen.queryByRole("tooltip")).toBeNull();
});

test("puts the tab's title and the sizes before and after trimming in the tooltip, not the browser's tip", async () => {
  answer([source("Rules file", 100, 2)]);
  render(<Tab itemId={7} title="Close its terminal" trimmed={{ beforeCharacters: 1363, afterCharacters: 1087 }} />);
  const list = await screen.findByRole("tooltip");
  expect(tab().hasAttribute("title")).toBe(false);
  expect(list.querySelector(".prompt-size-trimmed")!.textContent).toBe("First request before trimming: 1,363 characters · After: 1,087");
  expect(list.lastElementChild!.textContent).toBe("Close its terminal");
});

test("shows the name alone for an answer that fails, after another item's size", async () => {
  answer([source("Rules file", 100, 2)]);
  const { rerender } = render(<Tab itemId={7} />);
  await screen.findByRole("tooltip");
  vi.mocked(transport.invoke).mockImplementation(async () => {
    throw "This queue item no longer exists.";
  });
  rerender(<Tab itemId={8} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 8 }));
  await vi.waitFor(() => expect(tab().textContent).toBe("Raw prompt"));
});

test("shows the name alone for an answer without sources, and an empty green ring for no characters", async () => {
  vi.mocked(transport.invoke).mockImplementation(async () => ({ saved: true }));
  const { unmount } = render(<Tab itemId={7} />);
  await vi.waitFor(() => expect(transport.invoke).toHaveBeenCalledWith("prompt_size", { itemId: 7 }));
  expect(tab().textContent).toBe("Raw prompt");
  unmount();
  answer([]);
  render(<Tab itemId={9} />);
  await vi.waitFor(() => expect(tab().querySelector(".prompt-size-total")?.textContent).toBe("0"));
  expect(tab().querySelectorAll("circle")).toHaveLength(1);
  expect(tab().querySelector(".prompt-size")!.classList).toContain("green");
});

test("fills the ring by the share of 40,000 characters, and no further", async () => {
  answer([source("Rules file", 10_000, 2)]);
  const { container, unmount } = render(<Tab itemId={7} />);
  await screen.findByRole("tooltip");
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("25 75");
  expect(container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dashoffset")).toBe("25");
  expect(container.querySelector("tfoot")!.textContent).toBe("Total10,0002");
  expect(container.querySelector("strong")!.textContent).toBe("What this agent started with");
  expect(container.querySelector(".prompt-size-list p")).toBeNull();
  unmount();
  answer([source("Rules file", 50_000, 2)], false);
  const full = render(<Tab itemId={8} />);
  await screen.findByRole("tooltip");
  expect(full.container.querySelector(".prompt-size-fill")!.getAttribute("stroke-dasharray")).toBe("100 0");
  expect(full.container.querySelector(".prompt-size-list p")!.textContent).toBe("This agent started before Harness saved what it starts with, so these are the files as they are now.");
});

function source(name: string, characters: number, lines: number): PromptSource {
  return { name, characters, lines };
}
