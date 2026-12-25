import { type RefObject, useEffect, useRef, useState } from "react";
import { baseName, type Project } from "../util";
import { type DirEntry, useDir } from "../files";
import { showDialog } from "../follow/showDialog";

type Loaded = DirEntry[] | string | null;

// The Important files +: starts at the project's contexts, and steps into folders until a file is picked. Built in
// the page, not the Mac's file picker, so the phone can use it too. The Mac hides what git ignores and dot-folders.
export function FileDialog({ project, onAdd, onClose }: { project: Project; onAdd: (path: string) => Promise<string | null>; onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  // null at the list of contexts.
  const [dir, setDir] = useState<string | null>(null);
  const loaded = useDir(project.id, dir);
  const entries = chooseEntries(project, dir, loaded);
  const { adding, addError, setAddError, pick } = useAddFile(dialog, onAdd, setDir);
  const error = chooseError(addError, loaded);
  useModal(dialog);

  useEffect(() => setAddError(null), [dir]);

  // Up past a context goes back to the list of contexts.
  function up() {
    setDir(findParentInContexts(project, dir!));
  }

  return (
    <dialog
      ref={dialog}
      tabIndex={-1}
      className="connect"
      aria-labelledby="file-title"
      aria-describedby="file-location"
      onClose={onClose}
      onCancel={(e) => adding && e.preventDefault()}
    >
      <h2 id="file-title">Add an important file</h2>
      <p id="file-location" className="muted repo-note">
        {dir ?? "Project context"}
      </p>
      {dir !== null && (
        <button type="button" className="close" disabled={adding} onClick={up}>
          Up
        </button>
      )}
      <EntryList dir={dir} entries={entries} adding={adding} pick={pick} />
      <FolderNotes dir={dir} entries={entries} error={error} />
      <div className="settings-row settings-actions">
        <button type="button" className="close" disabled={adding} onClick={() => dialog.current!.close()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}

// The project's contexts as folders at the top, otherwise the folder's entries once loaded.
function chooseEntries(project: Project, dir: string | null, loaded: Loaded): DirEntry[] | null {
  if (dir === null) return project.project_contexts.map((f) => ({ name: baseName(f.path), path: f.path, dir: true }));
  return Array.isArray(loaded) ? loaded : null;
}

// Adding's error before the folder's own.
function chooseError(addError: string | null, loaded: Loaded): string | null {
  return addError || (typeof loaded === "string" ? loaded : null);
}

// The folder above `dir`, or null when that is outside every context.
function findParentInContexts(project: Project, dir: string): string | null {
  const parent = dir.replace(/\/[^/]*$/, "") || "/";
  return project.project_contexts.some((f) => isInFolder(parent, f.path)) ? parent : null;
}

function isInFolder(path: string, folder: string): boolean {
  return path === folder || path.startsWith(`${folder}/`);
}

// Steps into a folder, or adds a file and closes the dialog. Adding's error is cleared on moving to another folder,
// like the folder's own.
function useAddFile(dialog: RefObject<HTMLDialogElement | null>, onAdd: (path: string) => Promise<string | null>, setDir: (dir: string) => void) {
  const [adding, setAdding] = useState(false);
  const [addError, setAddError] = useState<string | null>(null);

  async function pick(e: DirEntry) {
    if (e.dir) return setDir(e.path);
    if (adding) return;
    setAdding(true);
    setAddError(null);
    const err = await onAdd(e.path);
    if (!err) return dialog.current?.close();
    setAddError(err);
    setAdding(false);
  }

  return { adding, addError, setAddError, pick };
}

// Opens the dialog with focus on it, and gives focus back to what had it on closing.
function useModal(dialog: RefObject<HTMLDialogElement | null>) {
  const [before] = useState(() => document.activeElement as HTMLElement);

  useEffect(() => {
    showDialog(dialog.current);
    dialog.current!.focus();
    return () => void (before.isConnected && before.focus());
  }, [before]);
}

function EntryList({ dir, entries, adding, pick }: { dir: string | null; entries: DirEntry[] | null; adding: boolean; pick: (e: DirEntry) => void }) {
  if (!entries || !entries.length) return null;
  return (
    <ul aria-label={dir === null ? "Project context" : "Files and folders"} className="repo-options folder-options file-options">
      {entries.map((e) => (
        <li key={e.path}>
          <button type="button" disabled={adding} onClick={() => pick(e)}>
            {e.dir ? `${e.name}/` : e.name}
          </button>
        </li>
      ))}
    </ul>
  );
}

// An empty folder, Loading…, or the error.
function FolderNotes({ dir, entries, error }: { dir: string | null; entries: DirEntry[] | null; error: string | null }) {
  return (
    <>
      {entries && !entries.length && <p className="muted">{dir === null ? "This project's context has no folders yet." : "Nothing to show in this folder."}</p>}
      {!entries && !error && <p className="muted">Loading…</p>}
      {error && <p className="error">{error}</p>}
    </>
  );
}
