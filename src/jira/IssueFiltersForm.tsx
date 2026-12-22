import { type FormEvent, useState } from "react";
import { EpicSelect } from "./EpicSelect";
import { type IssueFilters } from "./issueFilters";

type IssueFiltersFormProps = {
  // The Jira project the filters are for.
  code: string;
  saved: IssueFilters;
  submitLabel: string;
  submittingLabel: string;
  // Starts on the submit button, so that Enter goes on without any filter.
  focusSubmit?: boolean;
  cancelLabel: string;
  onCancel: () => void;
  // What it throws shows in the form, which keeps what was typed.
  onSubmit: (filters: IssueFilters) => Promise<unknown>;
};

// The filters on a Jira project's listed issues, each of them optional.
export function IssueFiltersForm({ code, saved, submitLabel, submittingLabel, focusSubmit, cancelLabel, onCancel, onSubmit }: IssueFiltersFormProps) {
  const [filters, setFilters] = useState(saved);
  const [submitting, setSubmitting] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const change = (changed: Partial<IssueFilters>) => setFilters((f) => ({ ...f, ...changed }));

  async function submit(e: FormEvent) {
    e.preventDefault();
    setSubmitting(true);
    setError(null);
    try {
      await onSubmit({ ...filters, search_term: filters.search_term.trim(), label: filters.label.trim(), jql: filters.jql.trim() });
    } catch (e) {
      setError(String(e));
      setSubmitting(false);
    }
  }

  return (
    <form className="issue-filters" onSubmit={submit}>
      <p className="muted">List only the issues that match every filter you fill in.</p>
      <EpicSelect code={code} epic={{ key: filters.epic_key, title: filters.epic_title }} onChange={({ key, title }) => change({ epic_key: key, epic_title: title })} />
      <label>
        Search term
        <input value={filters.search_term} onChange={(e) => change({ search_term: e.target.value })} />
      </label>
      <label>
        Label
        <input autoCapitalize="none" autoCorrect="off" spellCheck={false} value={filters.label} onChange={(e) => change({ label: e.target.value })} />
      </label>
      <label>
        JQL query
        <textarea rows={3} placeholder="priority = High AND created >= -30d" autoCapitalize="none" autoCorrect="off" spellCheck={false} value={filters.jql} onChange={(e) => change({ jql: e.target.value })} />
      </label>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={onCancel}>
          {cancelLabel}
        </button>
        <button className="close" autoFocus={focusSubmit} disabled={submitting} data-primary>
          {submitting ? submittingLabel : submitLabel}
        </button>
      </div>
    </form>
  );
}
