import { type KeyboardEvent, useState } from "react";
import { DriveKindIcon } from "../google/DriveKindIcon";
import type { DriveItem } from "../google/types";
import { useDriveItems } from "../google/useDriveItems";
import { useGoogleAccount } from "../google/useGoogleAccount";
import { updatedAgo } from "../newProject/updatedAgo";
import { isRemote } from "../transport";
import { isArrowKey, stepHighlight } from "./highlight";

// The Add project context dialog's Google Drive tab: a field that searches Drive or takes a link, over the files and
// folders it finds; or, while Google is not connected, a button that connects it. `exclude`: the ids on the list already.
export function GoogleDriveTab({ exclude, adding, phone, onStage }: { exclude: string[]; adding: boolean; phone: boolean; onStage: (item: DriveItem) => void }) {
  const { email, waiting, error, signIn, cancelSignIn } = useGoogleAccount();
  if (email) return <DrivePicker exclude={exclude} adding={adding} phone={phone} onPick={onStage} />;
  return (
    <>
      {email === null && (
        <div className="stage-row">
          <p className="muted drive-not-connected">{waiting ? "Answer on Google's page in your browser." : isRemote ? "Connect Google in Harness on your Mac." : "Google is not connected."}</p>
          {!isRemote && (
            <button type="button" className="close" onClick={waiting ? cancelSignIn : () => void signIn()}>
              {waiting ? "Cancel" : "Connect"}
            </button>
          )}
        </div>
      )}
      {error && <p className="error">{error}</p>}
    </>
  );
}

function DrivePicker({ exclude, adding, phone, onPick }: { exclude: string[]; adding: boolean; phone: boolean; onPick: (item: DriveItem) => void }) {
  const [typed, setTyped] = useState("");
  const [active, setActive] = useState(-1);
  const query = typed.trim();
  const { items, error } = useDriveItems(query);
  const matches = (items ?? []).filter((i) => !exclude.includes(i.id));

  function onKeyDown(e: KeyboardEvent<HTMLInputElement>) {
    if (isArrowKey(e.key)) {
      e.preventDefault();
      setActive((a) => stepHighlight(a, e.key, matches.length));
    } else if (e.key === "Enter") {
      e.preventDefault();
      // With one match, such as a link's, Enter takes it.
      const picked = matches[active] ?? (matches.length === 1 ? matches[0] : undefined);
      if (picked && !adding) onPick(picked);
    }
  }

  return (
    <>
      <input
        aria-label="Search Google Drive"
        // Shown once the account is known, so showModal could not focus it.
        autoFocus={!phone}
        role="combobox"
        aria-expanded={matches.length > 0}
        aria-controls="drive-options"
        aria-autocomplete="list"
        aria-activedescendant={matches[active] ? `drive-option-${active}` : undefined}
        placeholder="Search, or paste a link"
        autoComplete="off"
        spellCheck={false}
        readOnly={adding}
        value={typed}
        onChange={(e) => {
          setTyped(e.target.value);
          setActive(-1);
        }}
        onKeyDown={onKeyDown}
      />
      <ul id="drive-options" role="listbox" aria-label="Google Drive" className="repo-options folder-options drive-options">
        {matches.map((item, i) => (
          <li
            key={item.id}
            id={`drive-option-${i}`}
            role="option"
            aria-selected={i === active}
            // Keeps focus in the field.
            onMouseDown={(e) => e.preventDefault()}
            onClick={() => !adding && onPick(item)}
          >
            <DriveKindIcon kind={item.kind} />
            <span>{item.name}</span>
            <small className="muted">{[item.owner ?? "shared drive", item.opened_at && updatedAgo(item.opened_at, Date.now())].filter(Boolean).join(" · ")}</small>
          </li>
        ))}
      </ul>
      {error ? <p className="error">{error}</p> : !items ? <p className="muted repo-note">Loading…</p> : !matches.length && <p className="muted repo-note">Nothing in your Drive matches.</p>}
    </>
  );
}
