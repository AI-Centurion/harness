import { useState } from "react";
import { DriveKindIcon } from "../google/DriveKindIcon";
import type { DriveItem } from "../google/types";
import { useDriveItems } from "../google/useDriveItems";
import { useGoogleAccount } from "../google/useGoogleAccount";
import { driveContext } from "../dialogs/staged";
import { invoke, isRemote } from "../transport";
import { AddRow } from "./AddRow";
import type { Adding } from "./useAdding";
import { updatedAgo } from "./updatedAgo";

// The Google Drive part of the new project page: the files and folders opened last, a search by name, and a field for a
// link; or, while Google is not connected, a button that connects it.
export function GoogleDriveSection({ adding }: { adding: Adding }) {
  const account = useGoogleAccount();
  const { email } = account;
  return (
    <section className="source-column" aria-labelledby="google-drive-heading">
      <header>
        <h2 id="google-drive-heading">Google Drive</h2>
      </header>
      {email === undefined && !account.error && <p className="muted">Loading…</p>}
      {email === null && <NotConnected waiting={account.waiting} onConnect={() => void account.signIn()} onCancel={account.cancelSignIn} />}
      {account.error && <p className="error">{account.error}</p>}
      {email && <DriveItems email={email} adding={adding} />}
    </section>
  );
}

function NotConnected({ waiting, onConnect, onCancel }: { waiting: boolean; onConnect: () => void; onCancel: () => void }) {
  return (
    <section className="source-card" aria-label="Google Drive connection">
      <ul className="add-list">
        <li>
          <span className="add-row-text">
            <span className="add-row-name">{waiting ? "Answer on Google's page in your browser" : "Not connected"}</span>
            <small>{isRemote ? "Connect it in Harness on your Mac" : "Docs, sheets, slides and folders"}</small>
          </span>
          {!isRemote && (
            <button type="button" onClick={waiting ? onCancel : onConnect}>
              {waiting ? "Cancel" : "Connect"}
            </button>
          )}
        </li>
      </ul>
    </section>
  );
}

function DriveItems({ email, adding }: { email: string; adding: Adding }) {
  const [typed, setTyped] = useState("");
  const query = typed.trim();
  const { items, error } = useDriveItems(query);
  return (
    <>
      <input type="search" className="source-search" aria-label="Search Google Drive" placeholder="Search Google Drive" value={typed} onChange={(e) => setTyped(e.target.value)} />
      <section className="source-card" aria-label={query ? "Matching files" : "Recently opened"}>
        <header>
          <b>{query ? "Matching files" : "Recently opened"}</b>
          <small>{email}</small>
        </header>
        {error ? (
          <p className="error">{error}</p>
        ) : !items ? (
          <p className="muted">Loading…</p>
        ) : !items.length ? (
          <p className="muted">{query ? "Nothing in your Drive matches." : "Nothing opened yet."}</p>
        ) : (
          <ul className="add-list scrolls">
            {items.map((item) => (
              <DriveRow key={item.id} item={item} adding={adding} />
            ))}
          </ul>
        )}
      </section>
      <AddByLinkForm adding={adding} />
    </>
  );
}

function DriveRow({ item, adding }: { item: DriveItem; adding: Adding }) {
  const context = driveContext(item);
  const opened = item.opened_at && `opened ${updatedAgo(item.opened_at, Date.now())}`;
  const detail = [item.owner ?? "shared drive", opened].filter(Boolean).join(" · ");
  return <AddRow icon={<DriveKindIcon kind={item.kind} />} name={item.name} label={item.name} detail={detail} state={adding.stateOf(context)} onAdd={() => void adding.add(context)} />;
}

// A field that adds the file or folder a link leads to.
function AddByLinkForm({ adding }: { adding: Adding }) {
  const [link, setLink] = useState("");
  const [finding, setFinding] = useState(false);
  const [error, setError] = useState<string | null>(null);
  async function addLinked() {
    setError(null);
    setFinding(true);
    try {
      const [item] = link.includes("google.com/") ? await invoke<DriveItem[]>("find_drive_items", { query: link.trim() }) : [];
      if (!item) throw "That is not a link to a Google Drive file or folder.";
      setLink("");
      void adding.add(driveContext(item));
    } catch (e) {
      setError(String(e));
    }
    setFinding(false);
  }
  return (
    <>
      <form className="add-by-name" onSubmit={(e) => (e.preventDefault(), void addLinked())}>
        <input aria-label="Link to a doc or folder" placeholder="Link to a doc or folder" value={link} onChange={(e) => setLink(e.target.value)} />
        <button type="submit" disabled={!link.trim() || finding}>
          Add
        </button>
      </form>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
    </>
  );
}
