import { useEffect, useRef, useState } from "react";
import { invoke } from "../transport";
import { type JiraProject } from "./jira";

type AddJiraProjectDialogProps = {
  project: string;
  // The codes of the Jira projects the project already has, left out of the list.
  added: string[];
  onAdded: () => Promise<unknown>;
  onClose: () => void;
};

// The Jira group's +: the Jira projects the user can see, narrowed by typing, one added per click.
export function AddJiraProjectDialog({ project, added, onAdded, onClose }: AddJiraProjectDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  const [search, setSearch] = useState("");
  const [found, setFound] = useState<JiraProject[] | null>(null);
  const [adding, setAdding] = useState(false);
  const [error, setError] = useState<string | null>(null);

  // showModal focuses the search field, the first control.
  useEffect(() => dialog.current?.showModal(), []);

  useEffect(() => {
    let stopped = false;
    const timer = setTimeout(
      () =>
        invoke<JiraProject[]>("search_jira_projects", { search: search.trim() }).then(
          (projects) => !stopped && (setFound(projects ?? []), setError(null)),
          (e) => !stopped && setError(String(e)),
        ),
      search ? 300 : 0,
    );
    return () => {
      stopped = true;
      clearTimeout(timer);
    };
  }, [search]);

  async function add({ code, name }: JiraProject) {
    setAdding(true);
    setError(null);
    try {
      await invoke("add_jira_project", { project, code, name });
      await onAdded();
      dialog.current?.close();
    } catch (e) {
      setError(String(e));
      setAdding(false);
    }
  }

  const offered = found?.filter((p) => !added.includes(p.code));
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="add-jira-project-title" onClose={onClose}>
      <h2 id="add-jira-project-title">Add a Jira project</h2>
      <input aria-label="Search Jira projects" placeholder="Search by name or key" value={search} onChange={(e) => setSearch(e.target.value)} />
      {offered && offered.length > 0 && (
        <ul aria-label="Jira projects" className="repo-options folder-options file-options">
          {offered.map((p) => (
            <li key={p.code}>
              <button type="button" disabled={adding} onClick={() => add(p)}>
                {p.name} ({p.code})
              </button>
            </li>
          ))}
        </ul>
      )}
      {offered && !offered.length && <p className="muted">No other Jira project matches.</p>}
      {!offered && !error && <p className="muted">Loading…</p>}
      {error && <p className="error">{error}</p>}
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </div>
    </dialog>
  );
}
