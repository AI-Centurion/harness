import { ShowAllButton } from "./ShowAllButton";
import { type ArrangedPrs } from "./arrangePrs";

// "Show all" while pull requests I am not involved in are left out, "Show fewer" once they are listed.
export function PrListFoot({ arranged, all, onToggle }: { arranged: ArrangedPrs; all: boolean; onToggle: () => void }) {
  return arranged.hasOthers ? <ShowAllButton all={all} gap={arranged.markGap} onClick={onToggle} /> : null;
}
