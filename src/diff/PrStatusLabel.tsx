import { type PrStatus } from "./describePrStatus";

// `announced`: read out by a screen reader when it changes.
export const PrStatusLabel = ({ status, announced }: { status: PrStatus; announced: boolean }) => (
  <span className={`pr-state ${status.tone}`} role={announced ? "status" : undefined}>
    {status.label}
  </span>
);
