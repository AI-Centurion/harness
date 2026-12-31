// QueuePane: what each of the queue column's callbacks and the resize handle do to the app's state.
import { fireEvent, render } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import { makeItem } from "../mock/fixtures";
import type { Project } from "../util";
import { QueuePane } from "./QueuePane";
import { queueLayout } from "./usePhoneDrawers";

const column = vi.hoisted(() => ({ props: {} as Record<string, any> }));
const handle = vi.hoisted(() => ({ props: {} as Record<string, any> }));
vi.mock("../queue", () => ({ QueueColumn: (p: Record<string, any>) => ((column.props = p), null) }));
vi.mock("./ResizeHandle", () => ({ ResizeHandle: (p: Record<string, any>) => ((handle.props = p), null) }));

const context = { id: "p1", name: "Alpha" } as Project;
const item = makeItem({ id: 7, description: "Fix it", jira_url: "https://jira/WEB-1" });

function props() {
  return {
    context,
    queueOpen: true,
    closeQueue: vi.fn(),
    queueWidth: 300,
    setQueueWidth: vi.fn(),
    queueHere: [],
    queueError: null,
    setQueueError: vi.fn(),
    queueListError: "list failed",
    personas: null,
    ticket: null,
    openBrief: vi.fn(),
    queueAhead: null,
    queuePaused: false,
    queueLimit: null,
    queueFull: null,
    queueCall: vi.fn(),
    queueBusy: { items: new Map(), project: false },
    queueAdded: 0,
    setDeleteItem: vi.fn(),
    setArchiveItem: vi.fn(),
    archiveItemNow: vi.fn(async () => true),
    setSelectedId: vi.fn(),
    setView: vi.fn(),
    unread: vi.fn(() => new Set<string>()),
    archiveTarget: null,
    setArchiveTarget: vi.fn(),
    archivedItem: null,
    openArchived: vi.fn(),
    openNewItem: vi.fn(),
    showShortcuts: false,
    openLink: null,
  } as unknown as Parameters<typeof QueuePane>[0];
}

let p: ReturnType<typeof props>;
beforeEach(() => {
  column.props = {};
  handle.props = {};
  p = props();
});

test("passes the setting and the list error through, and the backdrop closes the queue", () => {
  const { container } = render(<QueuePane {...p} />);
  expect(column.props.showShortcut).toBe(false);
  expect(column.props.error).toBe("list failed");
  expect(column.props.openArchived).toBeNull();
  fireEvent.click(container.querySelector(".queue-backdrop")!);
  expect(p.closeQueue).toHaveBeenCalledTimes(1);
});

test("a drag that ends below the hiding width closes the queue, and one above keeps its width", () => {
  render(<QueuePane {...p} />);
  handle.props.done();
  const shrink = vi.mocked(p.setQueueWidth).mock.calls[0][0] as (w: number) => number;
  expect([shrink(159), shrink(160)]).toEqual([0, 160]);
});

test("each item action clears the queue error and asks for its dialog or archives at once", () => {
  render(<QueuePane {...p} />);
  column.props.onDelete(item);
  expect(p.setDeleteItem).toHaveBeenCalledWith(item);
  column.props.onArchive(item);
  expect(p.setArchiveItem).toHaveBeenCalledWith(item);
  column.props.onArchiveNow(item);
  expect(p.archiveItemNow).toHaveBeenCalledWith(item, false);
  expect(p.setQueueError).toHaveBeenCalledTimes(3);
  expect(p.setQueueError).toHaveBeenCalledWith(null);
});

test("opening a pull request, an issue or an archived item shows it and closes the queue", () => {
  render(<QueuePane {...p} />);
  column.props.onPr(41, "/code/alpha");
  expect(p.setView).toHaveBeenLastCalledWith({ session: "project", pr: 41, cwd: "/code/alpha" });
  column.props.onIssue(item, "jira");
  expect(p.setView).toHaveBeenLastCalledWith({ session: "project", label: "Fix it", jiraIssue: "https://jira/WEB-1" });
  column.props.onIssue(item, "github");
  expect(p.setView).toHaveBeenLastCalledWith({ session: "project", label: "Fix it", ticketIssue: 7 });
  expect(p.setSelectedId).toHaveBeenCalledTimes(3);
  expect(p.setSelectedId).toHaveBeenCalledWith("p1");
  column.props.onOpen(5, true);
  expect(p.openBrief).toHaveBeenCalledWith(5, true);
  const archived = { id: 9 };
  column.props.onOpenArchived(archived);
  expect(p.openArchived).toHaveBeenCalledWith(archived);
  expect(p.closeQueue).toHaveBeenCalledTimes(5);
});

test("an archived target, once shown, is cleared", () => {
  render(<QueuePane {...p} archivedItem={{ item: { id: 3 } } as never} />);
  expect(column.props.openArchived).toBe(3);
  column.props.onTargetShown();
  expect(p.setArchiveTarget).toHaveBeenCalledWith(null);
});

test("a closed queue has no backdrop, and a queue dragged shut no resize handle", () => {
  const { container } = render(<QueuePane {...p} queueOpen={false} queueWidth={0} />);
  expect(container.querySelector(".queue-backdrop")).toBeNull();
  expect(handle.props).toEqual({});
});

test("a narrow window shows the queue as an overlay, with no width of its own", () => {
  const narrow = vi.spyOn(queueLayout, "matches", "get").mockReturnValue(true);
  render(<QueuePane {...p} />);
  expect(column.props.width).toBeNull();
  narrow.mockReturnValue(false);
  render(<QueuePane {...p} />);
  expect(column.props.width).toBe(300);
  narrow.mockRestore();
});
