import { type ReactNode } from "react";

// A section's content, folded away under its heading while Archive is open, or the chat's body folded under its bar.
export function Fold({ open, id, children }: { open: boolean; id?: string; children: ReactNode }) {
  return (
    <div id={id} className="slide queue-fold" data-open={open} inert={!open}>
      <div>{children}</div>
    </div>
  );
}
