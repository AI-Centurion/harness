import { useEffect, useState } from "react";
import { invoke, poll } from "../transport";
import { isReadOnly, useMe } from "../sharing";
import { openLink } from "../util/links";

// A completed ticket whose issue could not be marked done (db/issue_links.rs `IssueError`).
type IssueError = { id: number; url: string; error: string };

const failure = (url: string) => (url.startsWith("https://github.com/") ? "GitHub issue was not closed" : "Jira issue was not marked done");

// The project's completed tickets whose GitHub or Jira issue is still open because closing it failed, each until dismissed.
export function IssueErrors({ project }: { project: string }) {
  const readOnly = isReadOnly(useMe());
  const [errors, setErrors] = useState<IssueError[]>([]);
  useEffect(() => {
    let stopped = false;
    const load = () => void poll<IssueError[]>("issue_errors", { project }).then((found) => !stopped && setErrors(found ?? []), () => {});
    setErrors([]);
    load();
    const timer = setInterval(load, 5000);
    return () => {
      stopped = true;
      clearInterval(timer);
    };
  }, [project]);
  const dismiss = (id: number) =>
    invoke("dismiss_issue_error", { id }).then(
      () => setErrors((all) => all.filter((e) => e.id !== id)),
      () => {},
    );
  return errors.map(({ id, url, error }) => (
    <div key={id} className="queue-issue-error" role="alert">
      <p className="error">
        T{id} is complete, but its {failure(url)}: {error}
      </p>
      <button onClick={() => openLink(url, true)}>Open issue</button>
      {!readOnly && <button onClick={() => dismiss(id)}>Dismiss</button>}
    </div>
  ));
}
