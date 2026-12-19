import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { type Project, useSavedScroll } from "../util";

// The id of the agent work line among the sidebar's entries: only the projects above it get agents.
export const AGENT_LINE = "__agent_line__";

export function useProjectDrag({ projects, active, loads, setProjects, setLoadError, load }: {
  projects: Project[];
  active: Project[];
  loads: MutableRefObject<number>;
  setProjects: Dispatch<SetStateAction<Project[]>>;
  setLoadError: Dispatch<SetStateAction<string | null>>;
  load: (quiet?: boolean) => Promise<void>;
}) {
  // The sidebar's entries in order: the projects above the agent work line, the line, then the projects below it.
  const entries = [
    ...active.filter((p) => !p.below_line).map((p) => p.id),
    AGENT_LINE,
    ...active.filter((p) => p.below_line).map((p) => p.id),
  ];
  // Dragging a project's name, or the line, moves it; `to` is the index in `entries` it goes in front of.
  const [drag, setDrag] = useState<{ id: string; to: number } | null>(null);
  // A touch starts the drag after a still press of 300 ms (`timer`, then `live`), so a finger can still scroll and tap.
  const dragStart = useRef<{ id: string; y: number; timer?: ReturnType<typeof setTimeout>; live?: boolean } | null>(null);
  const dragged = useRef(false);
  const projectList = useRef<HTMLUListElement>(null);
  useSavedScroll(projectList, "sidebarScroll", projects.length > 0);
  // A pointer listener cannot stop the page scrolling under a finger; a non-passive touchmove can.
  useEffect(() => {
    const list = projectList.current;
    const hold = (e: TouchEvent) => void (dragStart.current?.live && e.preventDefault());
    list?.addEventListener("touchmove", hold, { passive: false });
    return () => list?.removeEventListener("touchmove", hold);
  }, []);
  const dragFrom = drag ? entries.indexOf(drag.id) : -1;
  const dragMoves = drag && drag.to !== dragFrom && drag.to !== dragFrom + 1;
  const dragClass = (i: number) =>
    !drag ? undefined
    : i === dragFrom ? "dragging"
    : dragMoves && i === drag.to ? "drop-before"
    : dragMoves && drag.to === entries.length && i === entries.length - 1 ? "drop-after"
    : undefined;
  function dropIndex(list: Element, y: number) {
    const i = [...list.children].findIndex((li) => {
      const r = li.getBoundingClientRect();
      return y < r.top + r.height / 2;
    });
    return i < 0 ? list.children.length : i;
  }
  function endDrag() {
    clearTimeout(dragStart.current?.timer);
    dragStart.current = null;
    setDrag(null);
  }
  function dropProject() {
    if (!drag || !dragMoves) return endDrag();
    const order = [...entries];
    order.splice(dragFrom, 1);
    order.splice(drag.to > dragFrom ? drag.to - 1 : drag.to, 0, drag.id);
    const line = order.indexOf(AGENT_LINE);
    const below = order.slice(line + 1);
    const ids = [...order.slice(0, line), ...below];
    loads.current++; // a list_projects answer already on its way holds the old order: ignore it
    setProjects((ps) => [
      ...ids.map((id) => ({ ...ps.find((p) => p.id === id)!, below_line: below.includes(id) })),
      ...ps.filter((p) => p.archived || p.hidden),
    ]);
    invoke("reorder_projects", { ids, below }).catch((e) => setLoadError(String(e))).finally(() => load());
    endDrag();
  }
  return { entries, drag, setDrag, dragStart, dragged, projectList, dragClass, dropIndex, endDrag, dropProject };
}
