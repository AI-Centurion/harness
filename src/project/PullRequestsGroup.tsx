import { useEffect, useState } from "react";
import { type View, type Worker } from "../util";
import { PullIcon } from "../icons";
import { Group } from "./Group";
import { type FolderPr } from "./folderPr";
import { type FolderRepo, type Verdicts } from "./types";
import { type PullRequestPolls } from "./usePullRequestPolls";
import { usePrGrouping } from "./usePrGrouping";
import { GroupingSelect } from "./GroupingSelect";
import { PrList } from "./PrList";
import { arrangePrs, makeOpenPrTest } from "./arrangePrs";
import { PrNotes } from "./PrNotes";
import { PrListFoot } from "./PrListFoot";
import { type SharedRowProps } from "./ProjectSessions";

type PullRequestsGroupProps = {
  project: string;
  cwds: string[];
  pre: (cwd: string) => string;
  open: boolean;
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
  onWorker?: (id: number) => void;
  workers: Worker[];
  verdicts: Verdicts;
  worktreePrsOnly: boolean;
  prs: FolderPr[] | undefined;
  prHere: SharedRowProps["prHere"];
  repoList: FolderRepo[];
  repoErrors: string[];
  polls: PullRequestPolls;
  relevant: (p: FolderPr) => boolean;
  commented: Record<string, number[] | string>;
};

// The Pull requests group: the folders' pull requests, grouped as chosen on its heading.
export function PullRequestsGroup(props: PullRequestsGroupProps) {
  const { project, open, workers, repoList, polls, relevant } = props;
  const [prsAll, setPrsAll] = useState(false);
  const [grouping, setGrouping] = usePrGrouping(project);
  // Leaving the session (another session, another project, or folding this one) folds the list back.
  useEffect(() => {
    if (open) return;
    setPrsAll(false);
  }, [open]);
  const isOpen = makeOpenPrTest(props.view, props.rowKey);
  const filtered = props.worktreePrsOnly && repoList.length > 0;
  // A pull request another project's queue item is on is listed there, unless it is the one open here.
  const prs = props.prs?.filter((p) => props.prHere(p.cwd, p) || isOpen(p));
  const arranged = arrangePrs({ prs, filtered, relevant, isOpen, all: prsAll, grouping, cwds: props.cwds, workers });
  const loaded = repoList.length > 0;
  return (
    // Always rendered, so collapsing it also hides a folder's error or the loading note.
    <Group
      project={project}
      text="Pull requests"
      icon={<PullIcon />}
      fetches={polls.prsFetch}
      busy={polls.prsBusy}
      count={arranged.count}
      dot={arranged.dot}
      action={<GroupingSelect grouping={grouping} onChoose={setGrouping} />}
    >
      <PrNotes loaded={loaded} repoErrors={props.repoErrors} polls={polls} pre={props.pre} />
      {loaded && arranged.visible && (
        <PrList {...props} rows={arranged.visible} arranged={arranged} grouping={grouping} isOpen={isOpen}>
          <PrListFoot arranged={arranged} all={prsAll} onToggle={() => setPrsAll(!prsAll)} />
        </PrList>
      )}
    </Group>
  );
}
