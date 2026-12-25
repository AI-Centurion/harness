import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Project } from "../util";
import { useFollowedState } from "../follow/screenStates";
import { showDialog } from "../follow/showDialog";

// Whether the letters of `query` appear in `name` in order, ignoring case.
function isSubsequence(query: string, name: string): boolean {
  let at = 0;
  for (const letter of name) if (letter === query[at]) at++;
  return at === query.length;
}

export type Counts = (p: Project) => { actions: number; unread: number };

// The projects whose name holds the query's letters in order: names that start with the query first, then projects
// with action items (most first), then projects with unread items (most first), then the rest in the sidebar's order.
// The open project is last so that Cmd+T then Enter goes to another project.
export function matchProjects(projects: Project[], query: string, currentId: string | null, counts: Counts): Project[] {
  const q = query.trim().toLowerCase();
  const rank = (p: Project) => (p.id === currentId ? 2 : p.name.toLowerCase().startsWith(q) ? 0 : 1);
  return projects
    .filter((p) => isSubsequence(q, p.name.toLowerCase()))
    .map((p, i) => ({ p, i, rank: rank(p), ...counts(p) }))
    .sort((a, b) => a.rank - b.rank || b.actions - a.actions || b.unread - a.unread || a.i - b.i)
    .map(({ p }) => p);
}

// The red actions count and the blue unread count at the right of a row, each shown only above zero.
function SwitcherCounts({ actions, unread }: { actions: number; unread: number }) {
  return (
    <>
      {actions > 0 && (
        <span className="waiting" title={`${actions} waiting`}>
          {actions}
        </span>
      )}
      {unread > 0 && (
        <span className="waiting unread" title={`${unread} unread`}>
          {unread}
        </span>
      )}
    </>
  );
}

// Cmd/Ctrl+T: a box to type part of a project's name and a list of the projects that match. The arrow keys move the
// highlight, Enter or a click opens the project, Escape or a click outside closes the box.
export function ProjectSwitcher({ projects, currentId, counts, onPick, onClose }: { projects: Project[]; currentId: string | null; counts: Counts; onPick: (id: string) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useFollowedState("switcher-search", "");
  const [highlight, setHighlight] = useFollowedState("switcher-highlight", 0);
  const matches = matchProjects(projects, query, currentId, counts);
  useEffect(() => {
    showDialog(dialog.current);
    input.current?.focus();
  }, []);
  const pick = (id: string) => {
    onPick(id);
    dialog.current?.close();
  };
  const onKeyDown = (e: KeyboardEvent) => {
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      if (matches.length) setHighlight((h) => (h + (e.key === "ArrowDown" ? 1 : -1) + matches.length) % matches.length);
    } else if (e.key === "Enter" && matches[highlight]) {
      e.preventDefault();
      pick(matches[highlight].id);
    }
  };
  return (
    <dialog ref={dialog} className="connect switcher" aria-label="Switch project" onClose={onClose} onClick={(e) => e.target === e.currentTarget && dialog.current?.close()}>
      <input
        ref={input}
        type="text"
        role="combobox"
        aria-expanded
        aria-controls="switcher-list"
        aria-label="Project name"
        placeholder="Jump to a project"
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setHighlight(0);
        }}
        onKeyDown={onKeyDown}
      />
      <ul id="switcher-list" role="listbox">
        {matches.map((p, i) => (
          <li key={p.id} role="option" aria-selected={i === highlight} className={i === highlight ? "highlight" : undefined} onMouseMove={() => setHighlight(i)} onClick={() => pick(p.id)}>
            <span>{p.name}</span>
            <SwitcherCounts {...counts(p)} />
          </li>
        ))}
        {!matches.length && <li className="empty">No project matches</li>}
      </ul>
    </dialog>
  );
}
