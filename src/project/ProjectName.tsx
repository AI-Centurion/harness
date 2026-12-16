import { useState, type ReactNode } from "react";
import { type Project, useRefocus } from "../util";
import { PauseIcon } from "../icons";
import { NameField, type Submit } from "./NameField";

// A project's name, which opens the project or folds its list, with its counts after it; a double click or F2 turns it
// into a field that renames the project.
export function ProjectName({
  project,
  selected,
  collapsed,
  expandable,
  describedBy,
  onClick,
  onRename,
  children,
}: {
  project: Project;
  selected: boolean;
  collapsed: boolean;
  // Whether the project has a list under its name to fold.
  expandable: boolean;
  describedBy: string | undefined;
  onClick: () => void;
  onRename: Submit;
  children: ReactNode;
}) {
  const [renaming, setRenaming] = useState(false);
  const nameFocus = useRefocus();

  function stopRenaming() {
    nameFocus.arm();
    setRenaming(false);
  }

  if (renaming)
    return (
      <NameField
        id={`rename-${project.id}`}
        label="Project name"
        initial={project.name}
        onSubmit={async (name) => {
          const err = await onRename(name);
          if (!err) stopRenaming();
          return err;
        }}
        onCancel={stopRenaming}
      />
    );
  return (
    <button
      ref={nameFocus.ref}
      className="name"
      aria-current={selected ? "true" : undefined}
      aria-expanded={selected && expandable ? !collapsed : undefined}
      aria-describedby={describedBy}
      onClick={onClick}
      onDoubleClick={() => setRenaming(true)}
      onKeyDown={(e) => {
        if (e.key === "F2") {
          e.preventDefault();
          setRenaming(true);
        }
      }}
    >
      {project.paused && <PauseIcon label="Queue paused: no new item starts" className="paused-icon" />}
      {project.name}
      {children}
    </button>
  );
}
