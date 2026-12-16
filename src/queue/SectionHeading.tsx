import { type ReactNode } from "react";

// A section's heading, coloured by its class, with `marks` after its label; while Archive is open, the only thing the
// section shows, and a button that closes Archive.
export function SectionHeading({ label, dot, archive, onClose, marks }: { label: string; dot: "clarify" | "working" | "review" | "unread"; archive: boolean; onClose: () => void; marks?: ReactNode }) {
  return (
    <h3 className={`queue-heading-${dot}`}>
      {archive ? <button onClick={onClose}>{label}</button> : label}
      {marks}
    </h3>
  );
}
