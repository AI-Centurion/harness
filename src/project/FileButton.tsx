import type { ReactNode } from "react";

// `badge` follows the label, such as a timer's red count of runs needing attention.
export function FileButton({ label, nested, current, onOpen, badge }: { label: string; nested: boolean; current: boolean; onOpen: () => void; badge?: ReactNode }) {
  return (
    <button className={nested ? "item file nested" : "item file"} aria-current={current ? "true" : undefined} onClick={onOpen}>
      <span className="label">{label}</span>
      {badge}
    </button>
  );
}
