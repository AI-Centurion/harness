import { useState, type ReactNode } from "react";
import { baseName, type View } from "../util";
import { FileTree, toggled } from "../files";
import { type FileTrees } from "./types";

// Working tree and context rows whose file tree is shown, by path: a row's label toggles its tree.
export function useFileTrees(project: string, rowKey: string, view: View | null, onView: (v: View) => void): FileTrees {
  const [expanded, setExpanded] = useState<Set<string>>(() => new Set());
  const current = view?.session === rowKey && view.tree ? view.file : undefined;
  const expandLabel = (path: string, name: ReactNode) => {
    const on = expanded.has(path);
    const label = `${on ? "Hide" : "Show"} the files in ${baseName(path)}`;
    return (
      <button
        className="label toggle"
        aria-expanded={on}
        aria-label={label}
        title={label}
        onClick={(e) => {
          e.stopPropagation();
          setExpanded(toggled(expanded, path));
        }}
      >
        {name}
      </button>
    );
  };
  const fileTree = (path: string) =>
    expanded.has(path) && (
      <li key={`${path}\nfiles`}>
        <FileTree project={project} dir={path} depth={1} current={current} onOpen={(file, name) => onView({ session: rowKey, file, label: name, tree: true })} />
      </li>
    );
  return { expandLabel, fileTree };
}
