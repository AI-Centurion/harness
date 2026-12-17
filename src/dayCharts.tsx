import type { KeyboardEvent, ReactNode } from "react";

// A slice or bar that opens the archived items behind it, by click or by Enter or Space.
export const press = (go: () => void) => ({
  role: "button",
  tabIndex: 0,
  onClick: go,
  onKeyDown: (e: KeyboardEvent) => (e.key === "Enter" || e.key === " ") && (e.preventDefault(), go()),
});

type Day = { day: string };
type DayChart<D extends Day> = { days: D[]; value: (d: D) => number; text: (d: D) => string; series: number };

// The day with the largest value, whose text labels the top of a chart.
const topOf = <D extends Day>(days: D[], value: (d: D) => number) => days.reduce((a, d) => (value(d) > value(a) ? d : a));

// A chart's largest value, its first and last days under it, and the svg between them.
function DayFrame<D extends Day>({ days, top, text, children }: { days: D[]; top: D; text: (d: D) => string; children: ReactNode }) {
  return (
    <div className="metrics-timeline">
      <span className="metrics-timeline-max">{text(top)}</span>
      {/* One unit of width per day; the chart stretches to the card. */}
      <svg viewBox={`0 0 ${days.length} 100`} preserveAspectRatio="none">
        {children}
      </svg>
      <div className="metrics-timeline-axis">
        <span>{days[0].day}</span>
        {days.length > 1 && <span>{days[days.length - 1].day}</span>}
      </div>
    </div>
  );
}

// One vertical bar per day, sized to the largest value; with `open`, a bar opens that day's items.
export function Timeline<D extends Day>({ days, value, text, series, open }: DayChart<D> & { open?: (key: string, label: string) => void }) {
  const top = topOf(days, value);
  const max = value(top);
  return (
    <DayFrame days={days} top={top} text={text}>
      {days.map((d, i) => {
        const v = value(d);
        const label = `${d.day}: ${text(d)}`;
        const height = max ? (v / max) * 100 : 0;
        return (
          <g key={d.day} aria-label={label} {...(open ? press(() => open(`day:${d.day}`, `Finished ${d.day}`)) : {})}>
            <rect x={i} y={0} width={1} height={100} className="metrics-timeline-hit" />
            <rect x={i + 0.1} y={100 - height} width={0.8} height={height} style={{ fill: `var(--series-${series})` }} />
            <title>{label}</title>
          </g>
        );
      })}
    </DayFrame>
  );
}

// A line through each day's value, sized to the largest; days with `value` null break the line.
export function DayLine<D extends Day>({ days, value, text, series }: Omit<DayChart<D>, "value"> & { value: (d: D) => number | null }) {
  const known = (d: D) => value(d) ?? 0;
  const top = topOf(days, known);
  const max = known(top);
  const y = (d: D) => 100 - (max ? (known(d) / max) * 96 : 0);
  // Each run of days with a value, as one polyline through the middle of each day's column; a day alone is a short dash.
  const runs: [number, number][][] = [[]];
  days.forEach((d, i) => (value(d) === null ? runs.push([]) : runs[runs.length - 1].push([i + 0.5, y(d)])));
  const points = (r: [number, number][]) => (r.length === 1 ? [[r[0][0] - 0.3, r[0][1]], [r[0][0] + 0.3, r[0][1]]] : r).map((p) => p.join(",")).join(" ");
  return (
    <DayFrame days={days} top={top} text={text}>
      {runs
        .filter((r) => r.length > 0)
        .map((r) => (
          <polyline key={r[0][0]} points={points(r)} className="metrics-line" style={{ stroke: `var(--series-${series})` }} />
        ))}
      {days.map((d, i) =>
        value(d) === null ? null : (
          <g key={d.day} aria-label={`${d.day}: ${text(d)}`}>
            <rect x={i} y={0} width={1} height={100} className="metrics-timeline-hit" />
            <title>{`${d.day}: ${text(d)}`}</title>
          </g>
        ),
      )}
    </DayFrame>
  );
}
