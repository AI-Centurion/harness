import { useEffect, useRef, useState } from "react";
import { type Folder } from "../util";
import { CancelButton, closeDialog } from "./CancelButton";
import { useRepoSuggestions } from "./useRepoSuggestions";
import { useRepoCombobox } from "./useRepoCombobox";
import { useRestoreFocus } from "./useRestoreFocus";
import { type ContextProgress, type ContextTab, type ContextToAdd, markProgress, type Staged } from "./staged";
import { ContextTabs } from "./ContextTabs";
import { RepoTab } from "./RepoTab";
import { FolderTab } from "./FolderTab";
import { StagedList } from "./StagedList";
import { useFolderOptions } from "./useFolderOptions";
import { useFollowedState } from "../follow/screenStates";
import { showDialog } from "../follow/showDialog";

// The list with `item` added, unless it is on the list already or is a folder already in the project's context.
function stageItem(list: Staged[], item: ContextToAdd, contexts: string[]) {
  const listed = list.some((s) => s.kind === item.kind && s.value === item.value);
  return listed || (item.kind === "folder" && contexts.includes(item.value)) ? list : [...list, item];
}

// The Project context +: repositories (to clone) and folders go on a list, which Add to project adds to the project in
// one go. Nothing is cloned or added before that. The project's existing contexts are not listed here; the sidebar's
// trash button removes those. The phone lists the folders location set in Settings, the Mac can also open its picker.
export function AddContextsDialog({
  projectContexts,
  tab: startTab = "repo",
  onAdd,
  onClose,
}: {
  projectContexts: Folder[];
  tab?: ContextTab;
  // Adds the items in order, reporting each; resolves once all are done.
  onAdd: (items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>;
  onClose: () => void;
}) {
  const dialog = useRef<HTMLDialogElement>(null);
  const repoInput = useRef<HTMLInputElement>(null);
  const [tab, setTab] = useFollowedState("add-context-tab", startTab);
  const [staged, setStaged] = useState<Staged[]>([]);
  const [adding, setAdding] = useState(false);
  const [repo, setRepo] = useState("");
  const { repos, note, loading } = useRepoSuggestions();
  const combobox = useRepoCombobox(repo, setRepo, adding, repos);
  const { options, error: optionsError } = useFolderOptions();
  useRestoreFocus();
  // On a phone, focus in a field would bring the keyboard up over the list, so the dialog takes it instead.
  const [phone] = useState(() => matchMedia("(max-width: 700px)").matches);
  const contexts = projectContexts.map((f) => f.path);

  useEffect(() => {
    showDialog(dialog.current);
    dialog.current?.focus();
    if (!phone) repoInput.current?.focus();
  }, [phone]);

  function stage(item: ContextToAdd) {
    if (!adding) setStaged((list) => stageItem(list, { ...item, dependabot: true }, contexts));
  }

  function stageRepo() {
    const r = repo.trim();
    if (!r || adding) return;
    stage({ kind: "repo", value: r });
    setRepo("");
    repoInput.current?.focus();
  }

  function unstage(index: number) {
    setStaged((list) => list.filter((_, i) => i !== index));
  }

  function setDependabot(index: number, dependabot: boolean) {
    setStaged((list) => list.map((s, i) => (i === index ? { ...s, dependabot } : s)));
  }

  // The folders the Folder tab leaves out: those in the project's context already, and those on the list.
  const excluded = [...contexts, ...staged.filter((s) => s.kind === "folder").map((s) => s.value)];

  async function submit() {
    const items = staged.map(({ kind, value, dependabot }) => ({ kind, value, dependabot }));
    setAdding(true);
    setStaged(items.map((s, i) => (i === 0 ? { ...s, state: "adding" } : s)));
    const failed: Staged[] = [];
    await onAdd(items, (index, error) => {
      if (error) failed.push({ ...items[index], error });
      setStaged((list) => markProgress(list, index, error));
    });
    if (!failed.length) return closeDialog(dialog);
    setStaged(failed);
    setAdding(false);
  }

  return (
    <dialog
      ref={dialog}
      // Focusable, so the phone can put focus on the dialog instead of a field.
      tabIndex={-1}
      className="connect repo-dialog contexts-dialog"
      aria-labelledby="contexts-title"
      onClose={onClose}
      // Escape waits for the adding, so its result is not lost, and closes an open list of suggestions first.
      onCancel={(e) => (adding || combobox.matches.length) && e.preventDefault()}
    >
      <h2 id="contexts-title">Add project context</h2>
      <ContextTabs tab={tab} onTab={setTab} />
      <div id="contexts-panel" role="tabpanel" aria-labelledby={`contexts-tab-${tab}`} className="tab-panel">
        {tab === "repo" ? (
          <RepoTab repo={repo} adding={adding} combobox={combobox} note={note} loading={loading} inputRef={repoInput} onStage={stageRepo} />
        ) : (
          <FolderTab
            options={options}
            optionsError={optionsError}
            exclude={excluded}
            adding={adding}
            phone={phone}
            onStage={(path) => stage({ kind: "folder", value: path })}
          />
        )}
      </div>
      <StagedList staged={staged} adding={adding} onRemove={unstage} onDependabot={setDependabot} />
      <div className="settings-row settings-actions">
        <CancelButton dialog={dialog} disabled={adding} />
        <button type="button" className="close" data-primary disabled={!staged.length || adding} onClick={submit}>
          {adding ? "Adding…" : "Add to project"}
        </button>
      </div>
    </dialog>
  );
}
