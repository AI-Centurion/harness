import { type ReactNode } from "react";

// The chat's body, folded away under its bar while closed.
export function Fold({ open, id, children }: { open: boolean; id?: string; children: ReactNode }) {
  return (
    <div id={id} className="slide queue-fold" data-open={open} inert={!open}>
      <div>{children}</div>
    </div>
  );
}
