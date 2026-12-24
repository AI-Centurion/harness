import { type ReactNode } from "react";

// A section's heading, coloured by its class, with `marks` and `count` (shown by the styles, unless 0) after its label.
export function SectionHeading({ label, dot, marks, count }: { label: string; dot: "clarify" | "working" | "review" | "unread"; marks?: ReactNode; count: number }) {
  return (
    <h3 className={`queue-heading-${dot}`} data-count={count}>
      {label}
      {marks}
    </h3>
  );
}
