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

// The day with the largest value, which labels the top of a chart.
const topOf = <D extends Day>(days: D[], value: (d: D) => number) => days.reduce((a, d) => (value(d) > value(a) ? d : a));

// A chart's largest value `max`, its first and last days under it, and the svg between them.
function DayFrame({ days, max, children }: { days: Day[]; max: string; children: ReactNode }) {
  return (
    <div className="metrics-timeline">
      <span className="metrics-timeline-max">{max}</span>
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
    <DayFrame days={days} max={text(top)}>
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

type Point = [number, number];

// Each run of days with a value, as the points of one polyline through the middle of each day's column at height `y`.
function runsOf<D extends Day>(days: D[], value: (d: D) => number | null, y: (v: number) => number): Point[][] {
  const runs: Point[][] = [[]];
  days.forEach((d, i) => {
    const v = value(d);
    if (v === null) runs.push([]);
    else runs[runs.length - 1].push([i + 0.5, y(v)]);
  });
  return runs.filter((r) => r.length > 0);
}

// A run's `points` attribute; a day alone is a short dash.
const points = (r: Point[]) => (r.length === 1 ? [[r[0][0] - 0.3, r[0][1]], [r[0][0] + 0.3, r[0][1]]] : r).map((p) => p.join(",")).join(" ");

// One line of a `DayLines` chart: its name in the legend, each day's value (null where it has none), its colour.
export type DayLineSeries<D extends Day> = { label: string; value: (d: D) => number | null; series: number };

// A line per series through each day's value, all sized to the largest, under a legend naming them; days with a null
// value break that line. `format` writes one value.
export function DayLines<D extends Day>({ days, lines, format }: { days: D[]; lines: DayLineSeries<D>[]; format: (v: number) => string }) {
  const highest = (d: D) => Math.max(...lines.map((l) => l.value(d) ?? 0));
  const top = topOf(days, highest);
  const max = highest(top);
  const y = (v: number) => 100 - (max ? (v / max) * 96 : 0);
  const shown = (d: D) => lines.some((l) => l.value(d) !== null);
  const text = (d: D) =>
    lines
      .flatMap((l) => {
        const v = l.value(d);
        return v === null ? [] : [`${format(v)} ${l.label}`];
      })
      .join(", ");
  return (
    <>
      <ul className="metrics-legend row">
        {lines.map((l) => (
          <li key={l.label}>
            <span className="metrics-swatch" style={{ background: `var(--series-${l.series})` }} />
            {l.label}
          </li>
        ))}
      </ul>
      <DayFrame days={days} max={format(max)}>
        {lines.flatMap((l) =>
          runsOf(days, l.value, y).map((r) => <polyline key={`${l.label}:${r[0][0]}`} points={points(r)} className="metrics-line" style={{ stroke: `var(--series-${l.series})` }} />),
        )}
        {days.map((d, i) =>
          shown(d) ? (
            <g key={d.day} aria-label={`${d.day}: ${text(d)}`}>
              <rect x={i} y={0} width={1} height={100} className="metrics-timeline-hit" />
              <title>{`${d.day}: ${text(d)}`}</title>
            </g>
          ) : null,
        )}
      </DayFrame>
    </>
  );
}
