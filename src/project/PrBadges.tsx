import { deklonkOn, type Worker } from "../util";
import { CommentIcon, ReviewIcon } from "../icons";
import { RobotHead } from "../queue";
import { type FolderPr } from "./folderPr";
import { type Verdicts } from "./types";
import { DeklonkMark } from "./DeklonkMark";

const findYesVerdict = (verdicts: Verdicts, p: FolderPr) => verdicts.find((v) => v.yes && v.folder === p.cwd && v.number === p.number && v.head === p.headRefOid);

// The marks after a pull request's title.
export function PrBadges({ p, workers, verdicts, commented }: { p: FolderPr; workers: Worker[]; verdicts: Verdicts; commented: boolean }) {
  const verdict = findYesVerdict(verdicts, p);
  const deklonk = deklonkOn(workers, p.headRefName);
  return (
    <>
      {verdict && <RobotHead title={`Would merge by itself: ${verdict.reason}`} />}
      {deklonk && <DeklonkMark item={deklonk} />}
      {p.reviewer && <ReviewIcon />}
      {commented && <CommentIcon />}
    </>
  );
}
