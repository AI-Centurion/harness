import { useEffect, useRef } from "react";
import { coldNote, type OpenTicketRow, type PrVisibility, type PullRequest, type Repo, type Session, setWorktrees, useVerdicts, type View, type Worker } from "../util";
import { BranchIcon } from "../icons";
import { Group } from "./Group";
import { type FolderPr } from "./folderPr";
import { usePolls } from "./usePolls";
import { repoLabel, splitRepos, useFolderRepos } from "./useFolderRepos";
import { readCachedPrs } from "./prCleanup";
import { usePullRequestPolls } from "./usePullRequestPolls";
import { collectFoundFiles, groupFilesByFolder, listAddedFiles } from "./importantFiles";
import { makeRelevanceTest } from "./prFilters";
import { useFileTrees } from "./useFileTrees";
import { type RenameWorker } from "./WorkerRow";
import { ProjectContextGroup } from "./ProjectContextGroup";
import { ImportantFilesGroup } from "./ImportantFilesGroup";
import { ArtifactsGroup } from "./ArtifactsGroup";
import { SystemRunsGroup } from "./SystemRunsGroup";
import { BranchRows, listBranches } from "./BranchRows";
import { type SharedRowProps } from "./ProjectSessions";
import { useShownPrs } from "./useShownPrs";
import { findAgentBranch } from "./agentPrs";
import { WorkGroup } from "./WorkGroup";
import { TimersGroup } from "../timers/TimersGroup";
import { IssuesGroup } from "../issues/IssuesGroup";
import { JiraGroup } from "../jira/JiraGroup";

// A count shows once every folder has answered (an error lists no rows), not from the first one alone.
const countOnceKnown = (known: boolean, n: number) => (known ? n : undefined);

type SessionPanelProps = {
  workers?: Worker[];
  // The open ticket's row, null while no ticket is open.
  openTicketRow?: OpenTicketRow | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  // Keys (`unreadKey`) of what the user has not opened, for the blue dots.
  unread: Set<string>;
  // Its project's id, for the groups' collapsed state.
  project: string;
  // None for the project row.
  session?: Session;
  // Whether it is the System project's row, which lists the helper runs.
  system?: boolean;
  rowKey: string;
  // The project's project contexts, listed for the project row.
  projectContexts?: string[];
  onAddContexts?: () => void;
  onRemoveProjectContext?: (path: string) => void;
  // The files added under Important files, listed after the ones found in the folders.
  addedFiles?: string[];
  onAddFile?: () => void;
  onRemoveFile?: (path: string) => void;
  cwds: string[];
  open: boolean;
  // Which of the repository at a folder's pull requests the Pull requests group shows.
  prVisibility: (cwd: string) => PrVisibility;
  // Whether Dependabot's pull requests in the repository at a folder count as ones I am involved in.
  dependabotPrs: (cwd: string) => boolean;
  view: View | null;
  onView: (v: View) => void;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  prHere: SharedRowProps["prHere"];
};

export function SessionPanel(props: SessionPanelProps) {
  const { project, session, rowKey, projectContexts, cwds, open, view, onView, workers = [] } = props;
  const multi = cwds.length > 1;
  const folderRepos = useFolderRepos(projectContexts);
  const label = (cwd: string) => repoLabel(folderRepos, cwd);
  const pre = (cwd: string) => (multi ? `${label(cwd)} ` : "");
  const [repos, repoFetches, repoBusy] = usePolls<Repo>("git_repo", cwds, open, 5000);
  const { repoList, repoErrors } = splitRepos(repos, cwds);
  const prs = readCachedPrs(cwds);
  // The pull request poll outlives this render; it reads the latest test through the ref, set below before any poll
  // can answer.
  const relevantRef = useRef<(p: FolderPr) => boolean>(null!);
  const polls = usePullRequestPolls(cwds, open, props.onPrs, relevantRef, pre);
  const [filesBy, filesFetches, filesBusy] = usePolls<{ label: string; path: string }[]>("markdown_files", cwds, open, 5000);
  const files = collectFoundFiles(filesBy, cwds);
  const addedRows = listAddedFiles(props.addedFiles, files, cwds);
  // Searched once a minute, not with every pull request fetch: each search costs a point of GitHub's
  // GraphQL budget, and that list already polls every 5 s.
  const [commented] = usePolls<number[]>("commented_pull_requests", cwds, open, 60000);
  // Also in a repository that shows all, a relevant pull request's title wraps instead of being cut off.
  const relevant = makeRelevanceTest(project, repoList, commented, props.dependabotPrs);
  relevantRef.current = relevant;
  const verdicts = useVerdicts();
  useEffect(() => repoList.forEach((r) => setWorktrees(r.cwd, r.worktrees)), [repos]);
  // An item waiting on checks whose worker Harness closed has no agent to show or message.
  const running = workers.filter((w) => w.worker_pane);
  const reposKnown = cwds.every((cwd) => cwd in repos);
  const filesKnown = cwds.every((cwd) => cwd in filesBy);
  const branches = listBranches(repoList);
  const trees = useFileTrees(project, rowKey, view, onView);
  const shown = useShownPrs({ ...props, prs, workers, repoList, relevant, label });
  const agentRow = {
    unread: props.unread,
    openWorker: props.openTicketRow?.worker,
    onWorker: props.onWorker,
    onEndWorker: props.onEndWorker,
    onRenameWorker: props.onRenameWorker,
    trees,
    branchOf: (w: Worker) => findAgentBranch(w, prs, repoList),
  };

  return (
    <div className="slide" data-open={open} inert={!open}>
      <div className="panel">
        {session?.cold && <p className="muted">{coldNote(session.cold)}</p>}
        <WorkGroup
          project={project}
          rowKey={rowKey}
          onView={onView}
          workers={workers}
          running={running}
          repoList={repoList}
          verdicts={verdicts}
          shown={shown}
          repoErrors={repoErrors}
          label={label}
          polls={polls}
          agentRow={agentRow}
        />
        <ProjectRowGroups
          project={project}
          projectContexts={projectContexts}
          system={props.system}
          folderRepos={folderRepos}
          trees={trees}
          open={open}
          rowKey={rowKey}
          view={view}
          onView={onView}
          onAddContexts={props.onAddContexts}
          onRemoveProjectContext={props.onRemoveProjectContext}
        />
        <ImportantFilesGroup
          project={project}
          fetches={filesFetches}
          busy={filesBusy}
          count={countOnceKnown(filesKnown, files.length + addedRows.length)}
          blocks={groupFilesByFolder(multi, cwds, files, addedRows, label)}
          cwds={cwds}
          rowKey={rowKey}
          view={view}
          onView={onView}
          onAddFile={props.onAddFile}
          onRemoveFile={props.onRemoveFile}
        />
        <ArtifactsGroup project={project} sessionId={session?.sessionId} open={open} rowKey={rowKey} view={view} onView={onView} />
        <Group project={project} text="Branches" icon={<BranchIcon />} fetches={repoFetches} busy={repoBusy} count={countOnceKnown(reposKnown, branches.length)}>
          <BranchRows branches={branches} pre={pre} rowKey={rowKey} view={view} onView={onView} />
        </Group>
      </div>
    </div>
  );
}

type RowGroupProps = { project: string; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void };

// The groups only a project's row has: its GitHub and Jira issues, timers and project contexts, and the System
// project's helper runs.
function ProjectRowGroups({
  projectContexts,
  system,
  folderRepos,
  trees,
  onAddContexts,
  onRemoveProjectContext,
  ...row
}: RowGroupProps & {
  projectContexts?: string[];
  system?: boolean;
  folderRepos: ReturnType<typeof useFolderRepos>;
  trees: ReturnType<typeof useFileTrees>;
  onAddContexts?: () => void;
  onRemoveProjectContext?: (path: string) => void;
}) {
  return (
    <>
      {projectContexts && <IssuesGroup {...row} folderRepos={folderRepos} />}
      {projectContexts && <JiraGroup {...row} />}
      {projectContexts && <TimersGroup {...row} />}
      {system && <SystemRunsGroup {...row} />}
      {projectContexts && <ProjectContextGroup project={row.project} contexts={projectContexts} folderRepos={folderRepos} trees={trees} onAdd={onAddContexts} onRemove={onRemoveProjectContext} />}
    </>
  );
}
