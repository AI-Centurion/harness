import { useEffect, useRef } from "react";
import { invoke } from "../transport";
import { type FilteredJiraProject } from "./issueFilters";
import { IssueFiltersForm } from "./IssueFiltersForm";

type EditIssueFiltersDialogProps = {
  project: string;
  jiraProject: FilteredJiraProject;
  onSaved: () => Promise<unknown>;
  onClose: () => void;
};

// Changes or clears the filters of a Jira project added before.
export function EditIssueFiltersDialog({ project, jiraProject: { code, name, filters }, onSaved, onClose }: EditIssueFiltersDialogProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="edit-issue-filters-title" onClose={onClose}>
      <h2 id="edit-issue-filters-title">Filter the issues of {name}</h2>
      <IssueFiltersForm
        code={code}
        saved={filters}
        submitLabel="Save"
        submittingLabel="Saving…"
        cancelLabel="Cancel"
        onCancel={() => dialog.current?.close()}
        onSubmit={async (changed) => {
          await invoke("set_jira_project_filters", { project, code, filters: changed });
          await onSaved();
          dialog.current?.close();
        }}
      />
    </dialog>
  );
}
