import { useState, type KeyboardEvent } from "react";
import { isArrowKey, stepHighlight } from "./highlight";
import { filterFolders, findEnterFolder, type FolderOptions } from "./folderOptions";

// The filter field and the folders it leaves, once there are folders in the location.
export function FolderPicker({
  options,
  exclude,
  adding,
  phone,
  onPick,
}: {
  options: FolderOptions;
  // The project's contexts and the folders already on the list.
  exclude: string[];
  adding: boolean;
  phone: boolean;
  onPick: (path: string) => void;
}) {
  const [filter, setFilter] = useState("");
  const [active, setActive] = useState(-1);

  const typed = filter.trim().toLowerCase();
  const matches = filterFolders(options.folders, exclude, typed);
  const highlighted = findEnterFolder(matches, active);

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (isArrowKey(e.key)) {
      e.preventDefault();
      setActive((a) => stepHighlight(a, e.key, matches.length));
    } else if (e.key === "Enter" && highlighted) {
      e.preventDefault();
      onPick(highlighted.path);
    }
  }

  return (
    <>
      <input
        aria-label="Filter folders"
        // Shown once the folders have loaded, so showModal could not focus it.
        autoFocus={!phone}
        role="combobox"
        aria-expanded={matches.length > 0}
        aria-controls="folder-options"
        aria-autocomplete="list"
        aria-activedescendant={matches[active] ? `folder-option-${active}` : undefined}
        placeholder="Filter"
        autoComplete="off"
        spellCheck={false}
        readOnly={adding}
        value={filter}
        onChange={(e) => {
          setFilter(e.target.value);
          setActive(-1);
        }}
        onKeyDown={onKeyDown}
      />
      <ul id="folder-options" role="listbox" aria-label="Folders" className="repo-options folder-options">
        {matches.map((o, i) => (
          <li
            key={o.path}
            id={`folder-option-${i}`}
            role="option"
            aria-selected={i === active}
            // Keeps focus in the field.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => onPick(o.path)}
          >
            {o.name}
          </li>
        ))}
      </ul>
      {!matches.length && (
        <p className="muted repo-note">
          {typed ? "No folders match." : `Every folder in ${options.location} is in this project's context or on the list below.`}
        </p>
      )}
    </>
  );
}
