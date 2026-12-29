import { type Ref } from "react";
import { type RepoCombobox } from "./useRepoCombobox";

export function RepoField({ repo, cloning, loading, combobox, inputRef }: { repo: string; cloning: boolean; loading: boolean; combobox: RepoCombobox; inputRef: Ref<HTMLInputElement> }) {
  const { matches, active, highlighted } = combobox;
  return (
    <div className="repo-field">
      <input
        ref={inputRef}
        id="repo-input"
        role="combobox"
        aria-expanded={matches.length > 0}
        aria-controls="repo-options"
        aria-autocomplete="list"
        aria-activedescendant={highlighted ? `repo-option-${active}` : undefined}
        placeholder="owner/name or clone URL"
        autoComplete="off"
        spellCheck={false}
        // Read-only, not disabled, so focus stays in the field while cloning.
        readOnly={cloning}
        value={repo}
        onChange={(e) => combobox.onChange(e.target.value)}
        onKeyDown={combobox.onKeyDown}
        onBlur={combobox.onBlur}
      />
      {loading && <span className="spinner" role="status" aria-label="Finding repositories" />}
      <ul id="repo-options" role="listbox" aria-label="Suggestions" className="repo-options" hidden={!matches.length}>
        {matches.map((r, i) => (
          <li
            key={r}
            id={`repo-option-${i}`}
            role="option"
            aria-selected={i === active}
            // Keeps focus in the field, so its blur does not close the list before the click.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => combobox.pick(r)}
          >
            {r}
          </li>
        ))}
      </ul>
    </div>
  );
}
