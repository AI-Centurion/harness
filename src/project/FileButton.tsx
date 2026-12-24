import type { ReactNode } from "react";

// `dot` sits in the gutter left of the label, such as a timer's while it has unread runs.
export function FileButton({ label, current, onOpen, dot }: { label: string; current: boolean; onOpen: () => void; dot?: ReactNode }) {
  return (
    <button className="item file" aria-current={current ? "true" : undefined} onClick={onOpen}>
      {dot && <span className="gutter">{dot}</span>}
      <span className="label">{label}</span>
    </button>
  );
}
