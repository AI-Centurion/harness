import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { type Project, useSavedScroll } from "../util";

export function useProjectDrag({ projects, active, loads, setProjects, setLoadError, load }: {
  projects: Project[];
  active: Project[];
  loads: MutableRefObject<number>;
  setProjects: Dispatch<SetStateAction<Project[]>>;
  setLoadError: Dispatch<SetStateAction<string | null>>;
  load: (quiet?: boolean) => Promise<void>;
}) {
  // Dragging a project's name in the sidebar moves it; `to` is the index in `active` it goes in front of.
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
  const dragFrom = drag ? active.findIndex((p) => p.id === drag.id) : -1;
  const dragMoves = drag && drag.to !== dragFrom && drag.to !== dragFrom + 1;
  const dragClass = (i: number) =>
    !drag ? undefined
    : i === dragFrom ? "dragging"
    : dragMoves && i === drag.to ? "drop-before"
    : dragMoves && drag.to === active.length && i === active.length - 1 ? "drop-after"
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
    const ids = active.map((p) => p.id);
    ids.splice(dragFrom, 1);
    ids.splice(drag.to > dragFrom ? drag.to - 1 : drag.to, 0, drag.id);
    loads.current++; // a list_projects answer already on its way holds the old order: ignore it
    setProjects((ps) => [...ids.map((id) => ps.find((p) => p.id === id)!), ...ps.filter((p) => p.archived)]);
    invoke("reorder_projects", { ids }).catch((e) => setLoadError(String(e))).finally(() => load());
    endDrag();
  }
  return { drag, setDrag, dragStart, dragged, projectList, dragClass, dropIndex, endDrag, dropProject };
}
