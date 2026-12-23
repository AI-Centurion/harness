import { type ReactNode } from "react";

// A section's heading, coloured by its class, with `marks` and `count` (shown by the styles, unless 0) after its label;
// while Archive is open, the only thing the section shows, and a button that closes Archive.
export function SectionHeading({ label, dot, archive, onClose, marks, count }: { label: string; dot: "clarify" | "working" | "review" | "unread"; archive: boolean; onClose: () => void; marks?: ReactNode; count: number }) {
  return (
    <h3 className={`queue-heading-${dot}`} data-count={count}>
      {archive ? <button onClick={onClose}>{label}</button> : label}
      {marks}
    </h3>
  );
}
