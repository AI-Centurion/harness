import { useEffect, useState } from "react";
import { invoke } from "./transport";
import type { Project } from "./util";
import { useShowPane } from "./chat";
import { DayLines, Timeline } from "./dayCharts";

// One UTC day of work (harness_core::global_metrics::GlobalDay): pull requests merged and the lines they changed,
// items finished, and how many conversations' first prompts the proxy relayed and their average size in bytes before
// and after trimming.
export type GlobalDay = { day: string; prs: number; lines: number; tickets: number; prompts: number; avg_prompt_bytes: number; avg_trimmed_prompt_bytes: number };
// Every day from the first with any work to the last, all from the database. Merged pull requests are copied from
// GitHub in the background: `unread` names the repositories whose last copy failed, with why, and `importing` those
// whose first copy has not finished.
export type GlobalMetrics = { days: GlobalDay[]; unread: string[]; importing: string[] };

// How often the pane asks again while a repository's first copy runs.
const IMPORT_POLL_MS = 30_000;

const num = (n: number) => n.toLocaleString();

// The prompt size chart's lines: the average size of conversations' first prompts as sessions sent them, and as the proxy sent them on.
const promptLines = [
  { label: "before trimming", value: (d: GlobalDay) => (d.prompts ? d.avg_prompt_bytes : null), series: 4 },
  { label: "after trimming", value: (d: GlobalDay) => (d.prompts ? d.avg_trimmed_prompt_bytes : null), series: 1 },
];

// Work per day across every project, or one picked in the dropdown, over all of its history.
export function GlobalMetricsPane({ projects, onClose }: { projects: Project[]; onClose: () => void }) {
  const [project, setProject] = useState("");
  const [m, setM] = useState<GlobalMetrics | null>(null);
  const [error, setError] = useState<string | null>(null);
  const name = projects.find((p) => p.id === project)?.name ?? "All projects";
  useShowPane({ kind: "global-metrics", key: project || "all", name, pane: null });

  useEffect(() => {
    let live = true;
    let timer: ReturnType<typeof setTimeout>;
    const load = () =>
      invoke<GlobalMetrics>("global_metrics", { project: project || null }).then(
        (r) => {
          if (!live) return;
          setM(r);
          setError(null);
          if (r.importing.length) timer = setTimeout(load, IMPORT_POLL_MS);
        },
        (e) => live && setError(String(e)),
      );
    setM(null);
    load();
    return () => {
      live = false;
      clearTimeout(timer);
    };
  }, [project]);

  const days = m?.days ?? [];
  const none = <p className="muted">None recorded.</p>;
  const bars = (title: string, value: (d: GlobalDay) => number, series: number) => (
    <div className="metrics-card wide">
      <h3>{title}</h3>
      {days.some((d) => value(d) > 0) ? <Timeline days={days} value={value} text={(d) => num(value(d))} series={series} /> : none}
    </div>
  );

  return (
    <section className="metrics" aria-labelledby="global-metrics-title">
      <div className="metrics-head">
        <h2 id="global-metrics-title">Metrics</h2>
        <button type="button" className="close" onClick={onClose}>
          Close
        </button>
      </div>
      <div className="queue-archive-filters">
        <select aria-label="Project" value={project} onChange={(e) => setProject(e.target.value)}>
          <option value="">All projects</option>
          {projects.map((p) => (
            <option key={p.id} value={p.id}>
              {p.name}
            </option>
          ))}
        </select>
      </div>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      {m && m.importing.length > 0 && <p className="muted">Copying the last year of merged pull requests from GitHub for {m.importing.join(", ")}.</p>}
      {m && m.unread.length > 0 && <p className="muted">The last copy of merged pull requests from GitHub failed for {m.unread.join("; ")}.</p>}
      {m && (
        <div className="metrics-grid">
          {bars("Pull requests merged per day", (d) => d.prs, 1)}
          {bars("Lines of code changed per day", (d) => d.lines, 2)}
          {bars("Tickets finished per day", (d) => d.tickets, 3)}
          <div className="metrics-card wide">
            <h3>Average first prompt size per day</h3>
            <p className="muted">The first prompt of each conversation the proxy relayed, in all projects.</p>
            {days.some((d) => d.prompts > 0) ? <DayLines days={days} lines={promptLines} format={(v) => `${num(Math.round(v))} bytes`} /> : none}
          </div>
        </div>
      )}
    </section>
  );
}
