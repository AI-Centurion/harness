import { type ReactNode } from "react";
import { type View, type Worker } from "../util";
import { PullIcon } from "../icons";
import { Group } from "./Group";
import { type FolderPr } from "./folderPr";
import { type Verdicts } from "./types";
import { type PullRequestPolls } from "./usePullRequestPolls";
import { GroupingSelect } from "./GroupingSelect";
import { PrList } from "./PrList";
import { PrNotes } from "./PrNotes";
import { PrListFoot } from "./PrListFoot";
import { type ShownPrs } from "./useShownPrs";

type PullRequestsGroupProps = {
  project: string;
  pre: (cwd: string) => string;
  rowKey: string;
  onView: (v: View) => void;
  onWorker?: (id: number) => void;
  workers: Worker[];
  verdicts: Verdicts;
  shown: ShownPrs;
  repoErrors: string[];
  polls: PullRequestPolls;
  relevant: (p: FolderPr) => boolean;
  commented: Record<string, number[] | string>;
  // What sits under a pull request's row: its agents while Agents is collapsed.
  below: (p: FolderPr, depth: number) => ReactNode;
  under: Map<string, Worker[]>;
};

// The Pull requests group: the folders' pull requests, grouped as chosen on its heading.
export function PullRequestsGroup({ project, shown, polls, ...props }: PullRequestsGroupProps) {
  const { arranged, loaded, grouping } = shown;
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
      action={<GroupingSelect grouping={grouping} onChoose={shown.setGrouping} />}
    >
      <PrNotes loaded={loaded} repoErrors={props.repoErrors} polls={polls} pre={props.pre} />
      {loaded && arranged.visible && (
        <PrList {...props} rows={arranged.visible} arranged={arranged} grouping={grouping} isOpen={shown.isOpen}>
          <PrListFoot arranged={arranged} all={shown.all} onToggle={() => shown.setAll(!shown.all)} />
        </PrList>
      )}
    </Group>
  );
}
