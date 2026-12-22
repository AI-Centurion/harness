import { useEffect, useState } from "react";
import { invoke } from "../transport";

export type Epic = { key: string; title: string };

type EpicSelectProps = {
  // The Jira project whose epics are offered.
  code: string;
  // An empty key for no epic.
  epic: Epic;
  onChange: (epic: Epic) => void;
};

// The epics of a Jira project. The one picked before stays on offer while the list loads, and when it is not in it.
export function EpicSelect({ code, epic, onChange }: EpicSelectProps) {
  const [picked] = useState(epic);
  const [epics, setEpics] = useState<Epic[] | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let stopped = false;
    invoke<Epic[]>("jira_epics", { code }).then(
      (found) => !stopped && setEpics(found ?? []),
      (e) => !stopped && setError(String(e)),
    );
    return () => void (stopped = true);
  }, [code]);

  const listed = epics ?? [];
  const offered = picked.key && !listed.some((e) => e.key === picked.key) ? [picked, ...listed] : listed;
  return (
    <>
      <label>
        Epic
        <select value={epic.key} onChange={(e) => onChange(offered.find((o) => o.key === e.target.value) ?? { key: "", title: "" })}>
          <option value="">Any epic</option>
          {offered.map(({ key, title }) => (
            <option key={key} value={key}>
              {key} {title}
            </option>
          ))}
          {!epics && !error && <option disabled>Loading…</option>}
        </select>
      </label>
      {error && <p className="error">The epics could not be loaded. {error}</p>}
    </>
  );
}
