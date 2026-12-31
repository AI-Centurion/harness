import { useRef, useState, type KeyboardEvent } from "react";
import { plural, type Project, type PullRequest, type OpenTicketRow, type Row, type View, type Worker } from "../util";
import { type WaitingCounts } from "./labels";
import { AgentBubbles, Icon } from "../icons";
import { UsageBars } from "./UsageBars";
import { type RenameWorker } from "./WorkerRow";
import { type Submit } from "./NameField";
import { NameBadges } from "./NameBadges";
import { ProjectMenu } from "./ProjectMenu";
import { ProjectName } from "./ProjectName";
import { ProjectSessions, type SharedRowProps } from "./ProjectSessions";
import { RowNotes } from "./RowNotes";
import { openServer } from "./openServer";
import { ServersButton } from "./ServersButton";
import { useFollowedState } from "../follow/screenStates";

// A project row's class: "row", with its drag class while a project is dragged.
const rowClass = (dragClass?: string) => (dragClass ? `row ${dragClass}` : "row");

// Whether a key press on a project's row opens its actions menu: the context menu key, or Shift+F10.
const opensMenu = (e: KeyboardEvent) => e.key === "ContextMenu" || (e.shiftKey && e.key === "F10");

// "1 agent and 2 conversations running": the parts whose count is above 0.
function runningSummary({ workers, conversations }: { workers: number; conversations: number }) {
  const parts = [workers && plural(workers, "agent", "agents"), conversations && plural(conversations, "conversation", "conversations")].filter(Boolean);
  return `${parts.join(" and ")} running`;
}

export function ProjectRow({
  project,
  selected,
  folded,
  onToggleFolded,
  rows,
  waiting,
  unread,
  onSelect,
  onRename,
  onArchive,
  onDelete,
  onAddContexts,
  onRemoveProjectContext,
  onAddFile,
  onRemoveFile,
  onStopServer,
  onSettings,
  onMetrics,
  sessionsFetches,
  sessionsBusy,
  busy,
  onToggleAutomatic,
  productionQuality,
  accountTag,
  view,
  onView,
  onPrs,
  prHere,
  workers,
  agents = { workers: 0, conversations: 0 },
  openTicketRow,
  onWorker,
  onEndWorker,
  onRenameWorker,
  dragClass,
}: {
  // Set while a project is dragged in the sidebar: "dragging" on it, "drop-before" or "drop-after" where it will land.
  dragClass?: string;
  view: View | null;
  onView: (v: View) => void;
  // The selected project's queue items being worked on, listed under Agents.
  workers?: Worker[];
  // How many workers and conversations of the project run, shown beside its actions button.
  agents?: { workers: number; githubWorkers?: number; conversations: number };
  // The open ticket's row, null while no ticket is open.
  openTicketRow?: OpenTicketRow | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  prHere: SharedRowProps["prHere"];
  project: Project;
  selected: boolean;
  // The selected project's list is hidden; a click on its name hides or shows it.
  folded: boolean;
  onToggleFolded: () => void;
  rows: Row[];
  // Open questions and pull requests ready to merge, and whether an agent of the project is blocked.
  waiting: WaitingCounts;
  // Keys (`unreadKey`) of the project's things the user has not opened, for the blue dots and count.
  unread: Set<string>;
  onSelect: () => void;
  onRename: Submit;
  onArchive: () => Promise<string | null>;
  onDelete: () => void;
  // Opens the Add project context dialog, from the Project context +.
  onAddContexts: () => void;
  onRemoveProjectContext: (path: string) => Promise<string | null>;
  onAddFile: () => void;
  onRemoveFile: (path: string) => Promise<string | null>;
  // Stops a server of the project; resolves to an error message, or null.
  onStopServer: (id: number) => Promise<string | null>;
  onSettings: () => void;
  onMetrics: () => void;
  sessionsFetches: number;
  sessionsBusy: boolean;
  // A command runs on the project, so its menu's items do nothing until it ends.
  busy: boolean;
  onToggleAutomatic: () => void;
  productionQuality: boolean;
  // Short text and tooltip; see accountTag.
  accountTag: [string, string] | null;
}) {
  const [menuOpen, setMenuOpen] = useFollowedState(`project-menu:${project.id}`, false, { ownerOnly: true });
  const [error, setError] = useState<string | null>(null);
  // The view whose session panel the user hid; any new view (a later click) shows it again.
  const [hidden, setHidden] = useState<View | null>(null);
  const projectSelected = selected && !folded;
  const trigger = useRef<HTMLButtonElement>(null);
  const errorId = `row-${project.id}-error`;

  const selectOrFold = () => (selected ? onToggleFolded() : onSelect());

  async function showActionError(result: Promise<string | null>) {
    setError(await result);
  }

  const actions: [string, () => void][] = [
    ["Metrics…", onMetrics],
    ["Project settings…", onSettings],
    ["Archive", () => void showActionError(onArchive())],
    ["Delete project…", onDelete],
  ];

  return (
    <li
      className={rowClass(dragClass)}
      data-id={project.id}
      aria-busy={busy || undefined}
      onKeyDown={(e) => {
        if (!opensMenu(e)) return;
        e.preventDefault();
        setMenuOpen(true);
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        setMenuOpen(true);
      }}
    >
      {/* The agents' icons and the row's empty space act as the name does; the name's button is the keyboard's way. */}
      <div
        className="row-main"
        onClick={(e) => {
          if (e.target === e.currentTarget || (e.target as Element).closest(".agent-bubbles")) selectOrFold();
        }}
      >
        <ProjectName
          project={project}
          selected={selected}
          collapsed={folded}
          expandable={rows.length > 0}
          describedBy={error ? errorId : undefined}
          onClick={selectOrFold}
          onRename={onRename}
        >
          {/* A pull request row's dot repeats its queue item's, so it is not counted twice. */}
          <NameBadges waiting={waiting} unreadCount={unread.size} queue={project.queue} productionQuality={productionQuality} accountTag={accountTag} />
        </ProjectName>
        {agents.workers + agents.conversations > 0 && <AgentBubbles {...agents} summary={runningSummary(agents)} />}
        {project.servers.length > 0 && <ServersButton project={project.name} servers={project.servers} onOpen={(s) => void showActionError(openServer(s))} onStop={(id) => void showActionError(onStopServer(id))} />}
        <button
          ref={trigger}
          id={`actions-${project.id}`}
          className="more"
          aria-label={`Actions for ${project.name}`}
          aria-haspopup="menu"
          aria-expanded={menuOpen}
          onClick={() => setMenuOpen(true)}
        >
          <Icon>
            <path d="M2 3h8M2 6h8M2 9h8" />
          </Icon>
        </button>
        {menuOpen && (
          <ProjectMenu
            name={project.name}
            automatic={project.automatic}
            busy={busy}
            trigger={trigger}
            actions={actions}
            onToggleAutomatic={onToggleAutomatic}
            onClose={() => setMenuOpen(false)}
          />
        )}
      </div>
      <UsageBars usage={project.usage} />
      {rows.length > 0 && (
        <ProjectSessions
          rows={rows}
          open={projectSelected}
          hidden={hidden}
          onHide={setHidden}
          project={project}
          view={view}
          onView={onView}
          onPrs={onPrs}
          prHere={prHere}
          unread={unread}
          sessionsFetches={sessionsFetches}
          sessionsBusy={sessionsBusy}
          workers={workers}
          openTicketRow={openTicketRow}
          onWorker={onWorker}
          onEndWorker={onEndWorker}
          onRenameWorker={onRenameWorker}
          onAddFile={onAddFile}
          onRemoveFile={(path) => void showActionError(onRemoveFile(path))}
          onAddContexts={() => onAddContexts()}
          onRemoveProjectContext={(path) => void showActionError(onRemoveProjectContext(path))}
        />
      )}
      <RowNotes errorId={errorId} error={error} />
    </li>
  );
}
