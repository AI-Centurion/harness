import { type FormEvent, type Ref } from "react";
import { type RepoCombobox } from "./useRepoCombobox";
import { RepoField } from "./RepoField";

export function RepoTab({
  repo,
  adding,
  combobox,
  note,
  loading,
  inputRef,
  onStage,
}: {
  repo: string;
  adding: boolean;
  combobox: RepoCombobox;
  note: string | null;
  loading: boolean;
  inputRef: Ref<HTMLInputElement>;
  onStage: () => void;
}) {
  function submit(e: FormEvent) {
    e.preventDefault();
    onStage();
  }

  return (
    <form onSubmit={submit}>
      <label className="repo-label" htmlFor="repo-input">
        Repository
      </label>
      <div className="stage-row">
        <RepoField repo={repo} cloning={adding} combobox={combobox} loading={loading} inputRef={inputRef} />
        <button className="close" disabled={!repo.trim() || adding}>
          Add to list
        </button>
      </div>
      {note && <p className="muted repo-note">{note}</p>}
    </form>
  );
}
