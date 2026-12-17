import { render, renderHook, waitFor } from "@testing-library/react";
import type { ReactNode } from "react";
import { expect, test, vi } from "vitest";
import { ShownPaneContext, logKey, useShowPane, useShownPane, type ShownPane } from "../chat";
import { OWNER_ME } from "../mock/shared";
import { makeItem, makePr, makePrDiff, makeProject } from "../mock/fixtures";
import { BriefView } from "../queue";
import { ArchivedItemView, MetricsPane } from "../metrics";
import { GlobalMetricsPane } from "../globalMetrics";
import { BranchFileDiff, DiffView } from "../diff";
import { ArtifactView, FileView } from "../files";
import { LogView } from "../log";
import { itemTitle, type ArchivedItem } from "../util";
import { MeContext } from "../sharing";
import { backend, SHOWN } from "./chat.helpers";

test("a shown pane is told to the chat until it is not shown", () => {
  const set = vi.fn();
  const wrapper = ({ children }: { children: ReactNode }) => <ShownPaneContext.Provider value={[null, set]}>{children}</ShownPaneContext.Provider>;
  const { rerender, unmount } = renderHook(({ log }: { log: ShownPane | null }) => useShowPane(log), { wrapper, initialProps: { log: SHOWN as ShownPane | null } });
  expect(set).toHaveBeenLastCalledWith(SHOWN);
  rerender({ log: { ...SHOWN } });
  expect(set).toHaveBeenCalledTimes(1);
  rerender({ log: null });
  expect(set).toHaveBeenLastCalledWith(null);
  expect(set).toHaveBeenCalledTimes(2);
  unmount();
  expect(set).toHaveBeenCalledTimes(2);
});

test("with no provider there is no shown pane and showing one does nothing", () => {
  expect(renderHook(() => useShownPane()).result.current).toBeNull();
  expect(() => renderHook(() => useShowPane(SHOWN)).unmount()).not.toThrow();
});

// The pane each view tells the chat it shows, with the back end answering nothing.
function shownBy(ui: ReactNode) {
  backend(Object.fromEntries(["queue_brief", "project_metrics", "global_metrics", "pull_request_diff", "saved_pull_request_diff", "branch_file_diff", "read_file", "read_markdown", "open_artifact"].map((c) => [c, () => new Promise(() => {})])));
  const set = vi.fn();
  render(
    <MeContext.Provider value={OWNER_ME}>
      <ShownPaneContext.Provider value={[null, set]}>{ui}</ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
  return set.mock.calls[0]?.[0];
}

test("each kind of pane tells the chat what it shows", () => {
  const item = makeItem({ id: 7, description: "Fix the queue jump" });
  const archived: ArchivedItem = { ...item, times: {} as ArchivedItem["times"], spawned: {}, usage: { models: [], input: 0, output: 0, cache_read: 0, cache_write: 0, agent_secs: 0, sessions: 0 }, times_line: "", usage_line: "" } as ArchivedItem;
  const starter = { error: null, onOpen: () => {}, onStart: async () => true };
  const none = () => {};
  const pane = (kind: ShownPane["kind"], key: string, name: string, tmux: string | null = null) => ({ kind, key, name, pane: tmux });
  expect(shownBy(<BriefView item={item} error={null} personas={null} projects={[]} call={async () => true} running={undefined} chat={starter} onDelete={none} onArchive={none} onMoved={none} onPr={none} />)).toEqual(pane("brief", "7", itemTitle(item)));
  expect(shownBy(<ArchivedItemView item={archived} group={1} />)).toEqual(pane("archived", "7", itemTitle(item)));
  expect(shownBy(<MetricsPane project={makeProject("p1", "Widgets")} onClose={none} />)).toEqual(pane("metrics", "p1", "Widgets"));
  expect(shownBy(<GlobalMetricsPane projects={[makeProject("p1", "Widgets")]} onClose={none} />)).toEqual(pane("global-metrics", "all", "All projects"));
  expect(shownBy(<DiffView project="p1" name="Widgets" cwd="/r" number={5} workers={[]} production={false} multi={false} chat={starter} onMerged={none} onOpenPr={none} onSent={none} onWorker={none} />)).toEqual(pane("pr", "/r#5", "#5"));
  expect(shownBy(<BranchFileDiff cwd="/r" branch="feat" path="src/a.ts" from="src/b.ts" />)).toEqual(pane("branch-diff", "/r\nfeat\nsrc/b.ts\nsrc/a.ts", "a.ts on feat"));
  expect(shownBy(<BranchFileDiff cwd="/r" branch="feat" path="a.ts" />)).toEqual(pane("branch-diff", "/r\nfeat\n\na.ts", "a.ts on feat"));
  expect(shownBy(<FileView cwd="/r" path="src/a.ts" name="a.ts" project="p1" tree onSent={none} />)).toEqual(pane("file", "tree\np1\nsrc/a.ts", "a.ts"));
  expect(shownBy(<FileView cwd="/r" path="README.md" name="README.md" project="p1" onSent={none} />)).toEqual(pane("file", "md\n/r\nREADME.md", "README.md"));
  expect(shownBy(<ArtifactView url="https://claude.ai/a/1" name="Plan" />)).toEqual(pane("artifact", "https://claude.ai/a/1", "Plan"));
  expect(shownBy(<LogView sessionId="s1" transcript="t1" agent={{ name: "Fix it", working: false, pane: "%7" }} />)).toEqual(pane("log", "s1/t1", "Fix it", "%7"));
  expect(shownBy(<LogView sessionId="m1" transcript="m1" agent={{ name: "Meta", working: false, pane: "%9" }} assistant={{ intro: "", notice: null, bar: null }} />)).toEqual(pane("assistant", "m1", "Meta", "%9"));
  expect(shownBy(<LogView sessionId="" transcript="" agent={{ name: "Meta", working: false, pane: null }} assistant={{ intro: "", notice: null, bar: null }} />)).toBeUndefined();
});

test("a pull request's pane is named by its title once it has loaded", async () => {
  backend({ pull_request_diff: () => makePrDiff(makePr(5, { title: "Fix it" })), saved_pull_request_diff: () => null, pending_merge: () => null });
  const set = vi.fn();
  render(
    <MeContext.Provider value={OWNER_ME}>
      <ShownPaneContext.Provider value={[null, set]}>
        <DiffView project="p1" name="Widgets" cwd="/r" number={5} workers={[]} production={false} multi={false} chat={{ error: null, onOpen: () => {}, onStart: async () => true }} onMerged={() => {}} onOpenPr={() => {}} onSent={() => {}} onWorker={() => {}} />
      </ShownPaneContext.Provider>
    </MeContext.Provider>,
  );
  await waitFor(() => expect(set).toHaveBeenLastCalledWith({ kind: "pr", key: "/r#5", name: "Fix it (#5)", pane: null }));
});

test("a log's key is its session, with its transcript when that differs", () => {
  expect(logKey("s1", "s1")).toBe("s1");
  expect(logKey("s1", "t1")).toBe("s1/t1");
});
