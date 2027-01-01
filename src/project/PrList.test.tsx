import { fireEvent, render } from "@testing-library/react";
import { expect, onTestFinished, test, vi } from "vitest";
import { type FolderPr, prKey } from "./folderPr";
import { type GroupedPr } from "./groupPrs";
import { type ArrangedPrs } from "./arrangePrs";
import { PrList } from "./PrList";
import { PrName } from "./PrName";
import { PrRow } from "./PrRow";

const pr = (number: number) =>
  ({ number, title: `Title ${number}`, cwd: "/repo", headRefName: `b${number}`, state: "OPEN", checks: { state: "passed", failing: [], running: [] } }) as unknown as FolderPr;
const row = (number: number, depth = 0): GroupedPr<FolderPr> => ({ pr: pr(number), depth, repoPlace: undefined });

// Each row's class and, after it, what `below` was given for it, as `below:<number>:<blockClass>`.
const draw = (rows: GroupedPr<FolderPr>[], expanded: number[], props: Partial<Parameters<typeof PrList>[0]> = {}) => {
  const { container } = drawList(rows, expanded, props);
  return [...container.querySelectorAll("ul > li")].map((li) => li.getAttribute("data-below") ?? `${li.getAttribute("data-anchor")}:${li.className}`);
};

const drawList = (rows: GroupedPr<FolderPr>[], expanded: number[], props: Partial<Parameters<typeof PrList>[0]>) =>
  render(
    <PrList
      rows={rows}
      arranged={{ ready: () => false } as unknown as ArrangedPrs}
      label={() => "repo"}
      isOpen={() => false}
      rowKey="s"
      onView={() => {}}
      workers={[]}
      verdicts={[]}
      under={new Map()}
      agentIcons={() => <span />}
      isExpanded={(p) => expanded.includes(p.number)}
      below={(p, _depth, blockClass) => <li key={`below:${p.number}`} data-below={`${p.number}:${blockClass}`} />}
      {...props}
    >
      {null}
    </PrList>,
  );

test("each heading counts the rows under it, and rows that overlap sit in one block under it", () => {
  const overlap = Symbol("overlap");
  const rows = [{ ...row(1), heading: "Same", overlap }, { ...row(2), heading: "Same", overlap }, { ...row(3), heading: "Same" }, { ...row(4), heading: "Rest" }];
  const { container } = drawList(rows, [], {});
  expect([...container.querySelectorAll(".pr-list-heading")].map((h) => h.textContent)).toEqual(["Same3", "Rest1"]);
  const sets = [...container.querySelectorAll(".pr-overlap")];
  expect(sets.map((s) => [...s.querySelectorAll(".pr-number")].map((n) => n.textContent))).toEqual([["#1", "#2"]]);
});

test("a row ready to merge has a red dot, which the project's red count counts, and the others have none", () => {
  const { container } = drawList([row(1), row(2)], [], { arranged: { ready: (p: FolderPr) => p.number === 1 } as unknown as ArrangedPrs });
  expect([...container.querySelectorAll("li[data-anchor]")].map((li) => li.querySelector(".gutter > .dot")?.getAttribute("aria-label") ?? null)).toEqual(["Ready to merge", null]);
});

test("pressing a row's status line does nothing in a list that opens no agents", () => {
  const onError = vi.fn((e: Event) => e.preventDefault());
  window.addEventListener("error", onError);
  onTestFinished(() => window.removeEventListener("error", onError));
  const workers = [{ id: 5, branch: "b1", agent_working: true, worker_pane: "%5", state: "working", text: "Fix it" }] as unknown as Parameters<typeof PrList>[0]["workers"];
  const { container } = drawList([row(1)], [], { workers, agentIcons: undefined });
  fireEvent.click(container.querySelector("button.pr-status")!);
  expect(onError).not.toHaveBeenCalled();
});

test("an expanded pull request's descendants sit in its blue block, and the last one ends it", () => {
  expect(draw([row(1), row(2, 1), row(3, 2), row(4)], [1], { removable: true })).toEqual([
    "pull-request:1:removable",
    "1:in-block",
    "pull-request:2:removable in-block",
    "2:in-block",
    "pull-request:3:removable in-block block-end",
    "3:",
    "pull-request:4:removable",
    "4:",
  ]);
});

test("an expanded pull request with no descendants ends its own block without the end class, which its agents carry", () => {
  expect(draw([row(1), row(2)], [1], { removable: true })).toEqual(["pull-request:1:removable", "1:", "pull-request:2:removable", "2:"]);
});

test("an expanded descendant at the end of the block does not take the end class", () => {
  expect(draw([row(1), row(2, 1)], [1, 2], { removable: true })).toEqual(["pull-request:1:removable", "1:in-block", "pull-request:2:removable in-block", "2:"]);
});

const drawRow = (props: Partial<Parameters<typeof PrRow>[0]>) =>
  render(
    <PrRow p={pr(7)} depth={0} current={false} status={null} onOpen={() => {}} onOpenAgent={() => {}} {...props}>
      name
    </PrRow>,
  ).container;

test("a removable row with no block class has only the removable class", () => {
  expect(drawRow({ remove: <span /> }).querySelector("li")!.className).toBe("removable");
});

test("a Work row with no status shows no spinner", () => {
  expect(drawRow({ agentIcons: <span /> }).querySelector(".spinner")).toBeNull();
});

test("a Work row with a status shows a spinner labelled with it, and no status line", () => {
  const row = drawRow({ agentIcons: <span />, status: { text: "Checks running" } as Parameters<typeof PrRow>[0]["status"] });
  expect(row.querySelector(".spinner")!.getAttribute("aria-label")).toBe("Checks running");
  expect(row.querySelectorAll("li > *")).toHaveLength(2);
});

test("a long name keeps its last 16 letters apart, and a short one its second half", () => {
  const parts = (name: string) => {
    const { container, unmount } = render(<PrName name={name} />);
    const text = [".pr-name-start", ".pr-name-end"].map((c) => container.querySelector(c)!.textContent);
    unmount();
    return text;
  };
  expect(parts("feature/a-very-long-branch-name")).toEqual(["feature/a-very-l", "ong-branch-name"]);
  expect(parts("abcdef")).toEqual(["abc", "def"]);
});

test("a list that expands no pull request has no blue block", () => {
  expect(draw([row(1), row(2, 1)], [], { isExpanded: undefined, removable: true })).toEqual(["pull-request:1:removable", "1:", "pull-request:2:removable", "2:"]);
});

test("a row keeps its checks line while an agent that is not working is listed under it", () => {
  const checking = { ...row(1), pr: { ...pr(1), checks: { state: "pending", failing: [], running: [] } } as unknown as FolderPr };
  const under = new Map([[prKey(checking.pr), [{ id: 5 }] as unknown as Parameters<typeof PrList>[0]["workers"]]]);
  const { container } = drawList([checking], [], { under, agentIcons: undefined });
  expect(container.querySelector(".pr-status")?.textContent).toContain("Running checks");
});

test("a row with nothing running has no status line while an agent is listed under it", () => {
  const under = new Map([[prKey(pr(1)), [{ id: 5 }] as unknown as Parameters<typeof PrList>[0]["workers"]]]);
  const { container } = drawList([row(1)], [], { under, agentIcons: undefined });
  expect(container.querySelector(".pr-status")).toBeNull();
});
