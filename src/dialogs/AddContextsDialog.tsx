import { type RefObject, useEffect, useRef, useState } from "react";
import { type Folder } from "../util";
import { CancelButton, closeDialog } from "./CancelButton";
import { useRepoSuggestions } from "./useRepoSuggestions";
import { useRepoCombobox } from "./useRepoCombobox";
import { useRestoreFocus } from "./useRestoreFocus";
import { type ContextProgress, type ContextTab, type ContextToAdd, driveContext, TABS } from "./staged";
import { useStagedList } from "./useStagedList";
import { ContextTabs } from "./ContextTabs";
import { RepoTab } from "./RepoTab";
import { FolderTab } from "./FolderTab";
import { GoogleDriveTab } from "./GoogleDriveTab";
import { StagedList } from "./StagedList";
import { useFolderOptions } from "./useFolderOptions";
import { useFollowedState } from "../follow/screenStates";
import { showDialog } from "../follow/showDialog";
import { useMessagingEnabled } from "../settings/useMessagingEnabled";

// The Project context +: repositories (to clone), folders and Google Drive documents (to copy) go on a list, which Add to project adds to the project in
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
  // Google is only for the users messaging is on for.
  const googleEnabled = useMessagingEnabled();
  const [repo, setRepo] = useState("");
  const { repos, note, loading } = useRepoSuggestions();
  const { options, error: optionsError } = useFolderOptions();
  useRestoreFocus();
  // On a phone, focus in a field would bring the keyboard up over the list, so the dialog takes it instead.
  const [phone] = useState(() => matchMedia("(max-width: 700px)").matches);
  const contexts = projectContexts.map((f) => f.path);
  const { staged, adding, excluded, stage, unstage, setDependabot, submit } = useStagedList(contexts, onAdd, () => closeDialog(dialog));
  const combobox = useRepoCombobox(repo, setRepo, adding, repos);

  useEffect(() => {
    showDialog(dialog.current);
    dialog.current!.focus();
    if (!phone) repoInput.current?.focus();
  }, [phone]);

  function stageRepo() {
    const r = repo.trim();
    if (!r || adding) return;
    stage({ kind: "repo", value: r });
    setRepo("");
    repoInput.current!.focus();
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
      <ContextTabs tabs={TABS.filter(([kind]) => kind !== "drive" || googleEnabled)} tab={tab} onTab={setTab} />
      <div id="contexts-panel" role="tabpanel" aria-labelledby={`contexts-tab-${tab}`} className="tab-panel">
        {tab === "repo" ? (
          <RepoTab repo={repo} adding={adding} combobox={combobox} note={note} loading={loading} inputRef={repoInput} onStage={stageRepo} />
        ) : tab === "drive" ? (
          <GoogleDriveTab exclude={staged.filter((s) => s.kind === "drive").map((s) => s.value)} adding={adding} phone={phone} onStage={(item) => stage(driveContext(item))} />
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
      <DialogButtons dialog={dialog} adding={adding} listEmpty={!staged.length} onSubmit={submit} />
    </dialog>
  );
}

// Cancel, and Add to project, which says Adding… while the list goes in.
function DialogButtons({ dialog, adding, listEmpty, onSubmit }: { dialog: RefObject<HTMLDialogElement | null>; adding: boolean; listEmpty: boolean; onSubmit: () => void }) {
  return (
    <div className="settings-row settings-actions">
      <CancelButton dialog={dialog} disabled={adding} />
      <button type="button" className="close" data-primary disabled={listEmpty || adding} onClick={onSubmit}>
        {adding ? "Adding…" : "Add to project"}
      </button>
    </div>
  );
}
