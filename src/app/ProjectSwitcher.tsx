import { useEffect, useRef, useState, type KeyboardEvent } from "react";
import type { Project } from "../util";

// Whether the letters of `query` appear in `name` in order, ignoring case.
function isSubsequence(query: string, name: string): boolean {
  let at = 0;
  for (const letter of name) if (letter === query[at]) at++;
  return at === query.length;
}

// The projects whose name holds the query's letters in order: names that start with the query first, the open project
// last so that Cmd+T then Enter goes to another project; each group keeps the sidebar's order.
export function matchProjects(projects: Project[], query: string, currentId: string | null): Project[] {
  const q = query.trim().toLowerCase();
  const rank = (p: Project) => (p.id === currentId ? 2 : p.name.toLowerCase().startsWith(q) ? 0 : 1);
  return projects
    .filter((p) => isSubsequence(q, p.name.toLowerCase()))
    .map((p, i) => ({ p, i, rank: rank(p) }))
    .sort((a, b) => a.rank - b.rank || a.i - b.i)
    .map(({ p }) => p);
}

// Cmd/Ctrl+T: a box to type part of a project's name and a list of the projects that match. The arrow keys move the
// highlight, Enter or a click opens the project, Escape or a click outside closes the box.
export function ProjectSwitcher({ projects, currentId, onPick, onClose }: { projects: Project[]; currentId: string | null; onPick: (id: string) => void; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const [query, setQuery] = useState("");
  const [highlight, setHighlight] = useState(0);
  const matches = matchProjects(projects, query, currentId);
  useEffect(() => {
    dialog.current?.showModal();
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
            {p.name}
          </li>
        ))}
        {!matches.length && <li className="empty">No project matches</li>}
      </ul>
    </dialog>
  );
}
