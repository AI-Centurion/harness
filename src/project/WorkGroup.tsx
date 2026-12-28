import { type CSSProperties } from "react";
import { type View, type Worker } from "../util";
import { QueueIcon } from "../icons";
import { Group } from "./Group";
import { type FolderPr, prKey } from "./folderPr";
import { type FolderRepo, type Verdicts } from "./types";
import { type PullRequestPolls } from "./usePullRequestPolls";
import { GroupingSelect } from "./GroupingSelect";
import { PrList } from "./PrList";
import { PrNotes } from "./PrNotes";
import { PrErrorsWarning } from "./PrErrorsWarning";
import { listPrErrors } from "./prErrorList";
import { PrListFoot } from "./PrListFoot";
import { type ShownPrs } from "./useShownPrs";
import { PrAgentIcons } from "./PrAgentIcons";
import { toggleExpandedWorkRow, useExpandedWorkRows } from "./expandedWorkRows";
import { type AgentRowProps } from "./AgentWithTree";
import { WorkAgent } from "./WorkAgent";
import { pickAgentsDot } from "./AgentsGroup";
import { placeWork } from "./workRows";
import { useFollowedValue } from "../follow/screenStates";

type WorkGroupProps = {
  project: string;
  pre: (cwd: string) => string;
  rowKey: string;
  onView: (v: View) => void;
  workers: Worker[];
  // The agents with a pane open, conversations among them.
  running: Worker[];
  repoList: FolderRepo[];
  verdicts: Verdicts;
  shown: ShownPrs;
  // Each folder's failure to read its repository, by folder.
  repoErrors: Record<string, string>;
  // A folder's repository name.
  label: (cwd: string) => string;
  polls: PullRequestPolls;
  relevant: (p: FolderPr) => boolean;
  agentRow: AgentRowProps;
};

// The Work group, shown in place of Pull requests, Agents and Working trees while Settings' switch is on (workView.ts):
// pull requests, each with an icon per agent on it (conversations among them) at the right of its row, which show the
// agents under it; then the workers with no pull request, and the conversations with none. An agent's tree icon shows
// its working tree under it.
export function WorkGroup({ project, shown, polls, running, repoList, agentRow, repoErrors, label, ...props }: WorkGroupProps) {
  const { arranged, loaded, grouping } = shown;
  const errors = listPrErrors(repoErrors, polls.prsErrors, label);
  const { under, loose, talks } = placeWork(running, loaded ? (arranged.visible?.map((r) => r.pr) ?? []) : [], repoList);
  const count = (arranged.count ?? 0) + running.length;
  const agentsOn = (p: FolderPr) => under.get(prKey(p)) ?? [];
  const { rows, error } = useExpandedWorkRows();
  const expandedRows = useFollowedValue(`work-rows:${project}`, rows, { ownerOnly: true });
  const prRowName = (p: FolderPr) => `${project}/${prKey(p)}`;
  const isExpanded = (p: FolderPr) => expandedRows.includes(prRowName(p));
  const { branchOf, holdsTree: _, ...agentProps } = agentRow;
  const renderAgent = (w: Worker, branch?: string) => {
    const agentRowName = `${project}/agent-${w.id}`;
    return <WorkAgent key={`worker-${w.id}`} w={w} branch={branch} treeShown={expandedRows.includes(agentRowName)} onToggleTree={() => toggleExpandedWorkRow(agentRowName)} {...agentProps} />;
  };
  return (
    <Group
      project={project}
      text="Work"
      icon={<QueueIcon />}
      fetches={polls.prsFetch}
      busy={polls.prsBusy}
      count={loaded ? count : undefined}
      dot={pickAgentsDot(running, agentRow.unread) ?? arranged.dot}
      warning={<PrErrorsWarning errors={errors} />}
      action={<GroupingSelect grouping={grouping} onChoose={shown.setGrouping} />}
    >
      <div className="work">
        {error && <p className="error" role="alert">{error}</p>}
        <PrNotes loading={!loaded && !errors.length} polls={polls} />
        {loaded && arranged.visible && (
          <PrList
            {...props}
            onWorker={agentRow.onWorker}
            rows={arranged.visible}
            arranged={arranged}
            grouping={grouping}
            isOpen={shown.isOpen}
            under={under}
            removable
            agentIcons={(p) => <PrAgentIcons pr={p.number} agents={agentsOn(p)} unread={agentRow.unread} expanded={isExpanded(p)} onToggle={() => toggleExpandedWorkRow(prRowName(p))} />}
            isExpanded={(p) => agentsOn(p).length > 0 && isExpanded(p)}
            below={(p, depth, blockClass) =>
              agentsOn(p).length > 0 && (
                <li key={`agents:${prKey(p)}`} className={`pr-agents slide ${blockClass}`.trim()} style={{ "--depth": depth } as CSSProperties} data-open={isExpanded(p)} inert={!isExpanded(p)}>
                  <ul>{agentsOn(p).map((w) => renderAgent(w))}</ul>
                </li>
              )
            }
          >
            <PrListFoot arranged={arranged} all={shown.all} onToggle={() => shown.setAll(!shown.all)} />
          </PrList>
        )}
        <ul className="work-unlinked">{[...loose, ...talks].map((w) => renderAgent(w, branchOf?.(w)))}</ul>
      </div>
    </Group>
  );
}
