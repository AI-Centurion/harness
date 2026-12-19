import { type ReactNode, useRef } from "react";
import { type View, type Worker } from "../util";
import { QueueIcon } from "../icons";
import { Group } from "./Group";
import { type FolderPr, prKey } from "./folderPr";
import { type FolderRepo, type Verdicts } from "./types";
import { type PullRequestPolls } from "./usePullRequestPolls";
import { GroupingSelect } from "./GroupingSelect";
import { PrList } from "./PrList";
import { PrNotes } from "./PrNotes";
import { PrListFoot } from "./PrListFoot";
import { type ShownPrs } from "./useShownPrs";
import { PrAgents } from "./PrAgents";
import { type AgentRowProps, AgentWithTree } from "./AgentWithTree";
import { pickAgentsDot } from "./AgentsGroup";
import { RemoveButton } from "./RemoveButton";
import { listLooseTrees, placeWork } from "./workRows";
import { treeLabel } from "./trees";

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
  repoErrors: string[];
  polls: PullRequestPolls;
  relevant: (p: FolderPr) => boolean;
  commented: Record<string, number[] | string>;
  // The project's session rows, listed after its conversations.
  sessions?: ReactNode[];
  agentRow: Omit<AgentRowProps, "holdsTree">;
};

// The WORK group mockup (workMockup.ts): pull requests, each with its agents and their trees under it; then the
// workers with no pull request, the trees no agent holds, and the conversations. Every row has a trash button.
export function WorkGroup({ project, shown, polls, running, repoList, sessions = [], agentRow, ...props }: WorkGroupProps) {
  const { arranged, loaded, grouping } = shown;
  const head = useRef<HTMLElement>(null);
  const { under, loose, talks } = placeWork(running, loaded ? (arranged.visible?.map((r) => r.pr) ?? []) : [], repoList);
  const looseTrees = listLooseTrees(repoList, props.workers, running);
  // Every tree an agent holds shows under it.
  const row = {
    ...agentRow,
    holdsTree: (path: string | null) => !!path,
    removable: true,
  };
  const count = (arranged.count ?? 0) + running.length + looseTrees.length + sessions.length;
  return (
    <Group
      project={project}
      text="Work"
      icon={<QueueIcon />}
      fetches={polls.prsFetch}
      busy={polls.prsBusy}
      headRef={head}
      count={loaded ? count : undefined}
      dot={pickAgentsDot(running, agentRow.unread) ?? arranged.dot}
      action={<GroupingSelect grouping={grouping} onChoose={shown.setGrouping} />}
    >
      <div className="work">
        <PrNotes loaded={loaded} repoErrors={props.repoErrors} polls={polls} pre={props.pre} />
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
            below={(p, depth) => (
              <PrAgents key={`agents:${prKey(p)}`} p={p} depth={depth} agents={under.get(prKey(p))} homeward={() => undefined} home={head} {...row} />
            )}
          >
            <PrListFoot arranged={arranged} all={shown.all} onToggle={() => shown.setAll(!shown.all)} />
          </PrList>
        )}
        <ul>
          {loose.map((w) => (
            <AgentWithTree key={`worker-${w.id}`} w={w} {...row} />
          ))}
          {looseTrees.flatMap((t) => [
            <li key={t.path} className="item tree" title={t.path}>
              {agentRow.trees.expandLabel(t.path, treeLabel(t))}
              <RemoveButton label={`Remove ${treeLabel(t)}`} />
            </li>,
            agentRow.trees.fileTree(t.path),
          ])}
          {talks.map((w) => (
            <AgentWithTree key={`worker-${w.id}`} w={w} {...row} />
          ))}
          {sessions}
        </ul>
      </div>
    </Group>
  );
}
