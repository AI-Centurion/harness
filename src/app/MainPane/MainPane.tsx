import { type ReactNode } from "react";
import { invoke, isRemote } from "../../transport";
import { itemTitle, type Persona, phoneLayout, type Project, type Row, SIDEBAR_BREAKS, type View, waitingText } from "../../util";
import { PlusIcon, SidebarIcon, TalkIcon } from "../../icons";
import { SessionTerminal } from "../../terminal";
import { BranchFileDiff, type ChatStarter, DiffView } from "../../diff";
import { LogView } from "../../log";
import { BackupOffer, Setup } from "../../settings";
import { PhoneWelcome } from "../../phone";
import { ArchivedItemView, MetricsPane } from "../../metrics";
import { GlobalMetricsPane } from "../../globalMetrics";
import { NewProjectPage } from "../../newProject";
import { useNewProjectPage } from "./useNewProjectPage";
import { BriefView, TALK_HINT } from "../../queue";
import { newShortcut } from "../newShortcut";
import { AddContextsDialog, ArchiveDialog, type ContextProgress, type ContextToAdd, DeleteDialog, FileDialog, ProjectSettingsDialog } from "../../dialogs";
import { ArtifactView, FileView } from "../../files";
import type { Mutate, Setter } from "../types";
import type { Open, useQueueState } from "../useQueueState";
import { queueLayout, type usePhoneDrawers } from "../usePhoneDrawers";
import type { useNotificationTargets } from "../useNotificationTargets";
import type { useSessions } from "../useSessions";
import type { useSetupCheck } from "../useSetupCheck";
import type { useProjectCommands } from "../useProjectCommands";
import { ColdDialog } from "./ColdDialog";
import { SecretDialog } from "./SecretDialog";
import { AskControls } from "./AskControls";
import { AskMenu } from "./AskMenu";
import { IssuePane } from "../../issues/IssuePane";
import { JiraPane } from "../../jira/JiraPane";
import { TimerPane } from "../../timers/TimerPane";
import { QueueOpenButton } from "./QueueOpenButton";
import { HiddenPage } from "../../follow/HiddenPage";
import { useFollowSession } from "../../follow/session";
import { WindowDragStrip } from "../../macWindow";

type D = ReturnType<typeof usePhoneDrawers>;
type Q = ReturnType<typeof useQueueState>;
export type N = ReturnType<typeof useNotificationTargets>;
type S = ReturnType<typeof useSessions>;

// The middle of the window: its top bar, the project dialogs, and what is open (paneContent) above the terminals.
export function MainPane({ waitingTotal, collabUnread, openChat, chatButton, drawers, view, setView, viewRow, viewSession, terminals, openTerminalLink, context, selected, setSelectedId, projects, projectRows, setupCheck, projectCommands, projectDialog, paneTerminal, setPaneTerminal, showPane, agentPage, queue, personas, startConversation, showShortcuts }: {
  // Questions and pull requests waiting for the user across all projects, shown on the buttons that open the sidebar.
  waitingTotal: number;
  // Collaborations with unread messages, on the queue button while they show under the queue.
  collabUnread: number;
  // The phone's button that opens the shared chat (chat.tsx), when there is a chat.
  chatButton?: ReactNode;
  // An invited guest's way to the chat, where they pick a project, when no project is shown.
  openChat?: () => void;
  // The top bar's buttons that open the sidebar and the queue, as drawers or columns.
  drawers: Pick<D, "navButtonRef" | "navOpen" | "openNav" | "setSidebarWidth" | "queueOpen" | "openQueue" | "setQueueWidth">;
  view: View | null;
  setView: Setter<View | null>;
  viewRow: N["viewRow"];
  viewSession: N["viewSession"];
  terminals: N["terminals"];
  openTerminalLink: N["openTerminalLink"];
  context: Project | undefined;
  selected: Project | undefined;
  setSelectedId: Setter<string | null>;
  projects: Project[];
  projectRows: (p: Project) => Row[];
  setupCheck: ReturnType<typeof useSetupCheck>;
  // `busyProjects`: the ids of projects with a command running, and the command; their controls are disabled until it ends.
  projectCommands: Pick<ReturnType<typeof useProjectCommands>, "busyProjects" | "toggleQuality" | "setAccount" | "setPrVisibility" | "setDependabotPrs">;
  // The project dialog that is open (Add project context, important file, delete, archive or settings), and what it runs.
  projectDialog: {
    dialog: Open["dialog"];
    setDialog: Setter<Open["dialog"]>;
    dialogProject: Project | undefined;
    closeDialog: () => void;
    mutate: Mutate;
    load: S["load"];
    addContexts: (p: Project, items: ContextToAdd[], onProgress: ContextProgress) => Promise<void>;
    deleteProject: (id: string) => Promise<string | null>;
  };
  paneTerminal: string | null;
  setPaneTerminal: Setter<string | null>;
  showPane: (pane: string) => Promise<void>;
  agentPage: (log: ReactNode) => ReactNode;
  // The open queue item and the queue's commands.
  queue: Pick<Q, "openNewItem" | "openTalk" | "metricsShown" | "beforeMetrics" | "briefId" | "setBriefId" | "setShowBrief" | "briefItem" | "archivedItem" | "openWorker" | "workerAsked" | "projectWorkers" | "allQueue" | "queueError" | "setQueueError" | "queueCall" | "queueBusy" | "setDeleteItem" | "setArchiveItem">;
  personas: Persona[] | null;
  startConversation: (p: Project, text: string, images: string[], model?: string) => Promise<boolean>;
  // Whether New chat shows its keyboard shortcut (Settings' Show keyboard shortcuts on buttons).
  showShortcuts: boolean;
}) {
  const { navButtonRef, navOpen, openNav, setSidebarWidth, queueOpen, openQueue, setQueueWidth } = drawers;
  const { setup, setupLocked, endSetup } = setupCheck;
  const { busyProjects, toggleQuality, setAccount, setPrVisibility, setDependabotPrs } = projectCommands;
  const { dialog, setDialog, dialogProject, closeDialog, mutate, load, addContexts, deleteProject } = projectDialog;
  const { openNewItem, openTalk, metricsShown, beforeMetrics, briefId, setBriefId, setShowBrief, briefItem, archivedItem, openWorker, workerAsked, projectWorkers, allQueue, queueError, setQueueError, queueCall, queueBusy, setDeleteItem, setArchiveItem } = queue;
  // Closes a metrics pane, back to the project and page shown before it opened.
  function closeMetrics() {
    const b = beforeMetrics.current;
    beforeMetrics.current = null;
    if (b) setSelectedId(b.project);
    setView(b ? b.view : { session: view!.session });
  }

  const presenterHidden = useFollowSession((s) => s.hidden);
  // Starts a conversation in project `p` from a dialog that shows the error of the last start.
  const chatIn = (p: Project): ChatStarter => ({ error: queueError, onOpen: () => setQueueError(null), onStart: (text, images, model) => startConversation(p, text, images, model) });
  // Starts a conversation in the shown project with `text`, the thing a pane shows.
  const startChat = (text: string) => startConversation(selected!, text, []);
  // The project a queue item belongs to, which an archived item opened from the all-projects metrics may not be.
  const itemProject = (projectId: string) => projects.find((p) => p.id === projectId) ?? selected!;

  // Nothing in it: no folder and no session running.
  const empty = !!selected && !selected.project_contexts.length && projectRows(selected).every((r) => r.project);
  const newProjectPage = useNewProjectPage(selected, empty, view);

  function paneContent() {
    // A working item shows its worker's page instead of its brief; an open brief switches when the worker starts.
    if (openWorker?.worker_session_id)
      return agentPage(
        <>
          {openWorker.waiting && (
            <p className="waiting-tree">
              {waitingText(openWorker.waiting)}
            </p>
          )}
          <LogView
            key={`worker-${openWorker.id}`}
            sessionId={openWorker.worker_session_id}
            transcript={openWorker.worker_session_id}
            agent={{ name: itemTitle(openWorker), agentName: openWorker.agent_name, onGitHub: openWorker.agent_on_github, githubEndsAt: openWorker.agent_github_ends_at, working: openWorker.agent_working, compacting: openWorker.agent_compacting, pane: openWorker.worker_pane, persona: openWorker.persona, model: openWorker.model, tokens: openWorker.agent_tokens, contextWindow: openWorker.agent_context_window, asked: openWorker.agent_asked ?? workerAsked }}
            conversation={openWorker.state === "talking"}
            onTerminal={showPane}
            handoff={{ id: openWorker.id, kind: openWorker.agent_kind, folder: openWorker.agent_folder }}
            terminal={!!paneTerminal}
            onTranscript={() => setPaneTerminal(null)}
            itemId={openWorker.id}
            project={openWorker.project_id}
          />
        </>
      );
    if (briefId !== null)
      return briefItem ? (
        <BriefView
          key={briefItem.id}
          item={briefItem}
          lead={allQueue.find((i) => i.id === briefItem.lead_id)}
          error={queueError}
          personas={personas}
          projects={projects}
          call={queueCall}
          running={queueBusy.items.get(briefItem.id)}
          chat={chatIn(selected!)}
          onDelete={() => (setQueueError(null), setDeleteItem(briefItem))}
          onArchive={() => (setQueueError(null), setArchiveItem(briefItem))}
          onMoved={() => setBriefId(null)}
          onPr={(pr, cwd) => (context && setSelectedId(context.id), setView({ session: "project", pr, cwd }))}
        />
      ) : (
        <p className="muted">This item is no longer in the queue.</p>
      );
    if (archivedItem) return <ArchivedItemView key={archivedItem.item.id} {...archivedItem} projects={projects} chat={chatIn(itemProject(archivedItem.item.project_id))} />;
    if (metricsShown && view?.global) return <GlobalMetricsPane projects={projects} onClose={closeMetrics} />;
    if (metricsShown && selected) return <MetricsPane key={selected.id} project={selected} onClose={closeMetrics} />;
    // A helper run in System: that project has no folder, so this comes before the empty check.
    if (view?.run !== undefined) return agentPage(<LogView key={`run-${view.run}`} sessionId={view.run} transcript={view.run} agent={{ name: view.label ?? "Helper run", working: false }} />);
    // Issues too open in a project with no folder.
    if (selected && view?.jiraIssue !== undefined)
      return (
        <JiraPane
          key={view.jiraIssue}
          project={selected.id}
          url={view.jiraIssue}
          hasTicket={allQueue.some((i) => i.jira_url === view.jiraIssue)}
          onChat={startChat}
        />
      );
    if (selected && view?.ticketIssue !== undefined)
      return <IssuePane key={`ticket${view.ticketIssue}`} project={selected.id} ticket={view.ticketIssue} onChat={startChat} />;
    if (selected && newProjectPage.shown)
      return (
        <NewProjectPage
          key={selected.id}
          name={selected.name}
          onAdd={(items, onProgress) => (newProjectPage.keep(), addContexts(selected, items, onProgress))}
          onChat={openTalk}
          onNewItem={openNewItem}
        />
      );
    if (!viewRow) return <p className="muted">Select a session or agent to show it here.</p>;
    // Only from the view that asked, so a late reply does not move a user who has gone elsewhere.
    const showTerminal = () =>
      setView((v) => (v && view && v.session === view.session && v.pr === view.pr && v.cwd === view.cwd && v.file === view.file ? { session: v.session } : v));
    if (view?.branch !== undefined && view.file !== undefined && view.cwd !== undefined)
      return <BranchFileDiff key={`${view.cwd}\n${view.branch}\n${view.file}`} cwd={view.cwd} branch={view.branch} path={view.file} from={view.from} onChat={startChat} />;
    if (view?.file !== undefined)
      return (
        <FileView
          key={`${viewRow.key}/${view.file}`}
          cwd={view.cwd ?? viewSession?.cwd ?? viewRow.cwds[0] ?? ""}
          path={view.file}
          name={view.label ?? view.file}
          project={selected!.id}
          tree={view.tree}
          onSent={showTerminal}
          onChat={startChat}
        />
      );
    if (view?.artifact !== undefined) return <ArtifactView url={view.artifact} name={view.label ?? view.artifact} onChat={startChat} />;
    if (view?.issue !== undefined && view.cwd !== undefined)
      return <IssuePane key={`${view.cwd}#issue${view.issue}`} project={selected!.id} cwd={view.cwd} number={view.issue} onChat={startChat} />;
    if (view?.timer !== undefined)
      return (
        <TimerPane
          key={`timer-${view.timer}`}
          project={selected!.id}
          id={view.timer}
          onChat={startChat}
          onRun={(item) => {
            setBriefId(item);
            setShowBrief(false);
          }}
          onOpen={(timer) => setView(timer === null ? { session: view.session } : { session: view.session, timer })}
        />
      );
    if (view?.pr !== undefined)
      return view.cwd ? (
        <DiffView
          key={`${view.cwd}#${view.pr}`}
          project={selected!.id}
          name={selected!.name}
          cwd={view.cwd}
          number={view.pr}
          workers={projectWorkers}
          multi={viewRow.cwds.length > 1}
          chat={chatIn(selected!)}
          onMerged={showTerminal}
          onOpenPr={(pr) => setView({ session: view.session, pr, cwd: view.cwd })}
          onSent={showTerminal}
          onWorker={(id) => {
            setBriefId(id);
            setShowBrief(false);
          }}
        />
      ) : (
        <p className="muted">This session is not running.</p>
      );
    if (viewRow.tmux) return null;
    return viewSession ? (
      <p className="muted">This session is not running inside tmux, so it cannot be shown here.</p>
    ) : (
      <p className="muted">This session is not running.</p>
    );
  }

  // Rendered in the top bar (narrow windows and the phone) and on the project's title row (wide windows); CSS shows one.
  const waitingSuffix = waitingTotal > 0 ? `, ${waitingTotal} waiting` : "";
  const waitingBadge = waitingTotal > 0 && <span className="waiting">{waitingTotal}</span>;
  const sidebarOpenButton = (
    <button className="sidebar-open-button" aria-label={`Show sidebar${waitingSuffix}`} title={`Show sidebar${waitingSuffix}`} onClick={() => setSidebarWidth(SIDEBAR_BREAKS.min)}>
      <SidebarIcon />
      {waitingBadge}
    </button>
  );
  const queueOpenButton = context && !setupLocked && !metricsShown && (
    <QueueOpenButton name={context.name} queue={context.queue} collabUnread={collabUnread} open={queueOpen} onOpen={() => (queueLayout.matches ? openQueue() : setQueueWidth(500))} />
  );

  return (
      <main className="main">
        <div className="main-bar" data-tauri-drag-region>
          <button
            ref={navButtonRef}
            className="nav-open-button"
            aria-label={`Projects and sessions${waitingSuffix}`}
            aria-controls="nav"
            aria-expanded={navOpen}
            onClick={openNav}
          >
            ☰
            {waitingBadge}
          </button>
          {sidebarOpenButton}
          <h1 className="main-title">
            {view && viewRow && (
              <span className="muted">
                {view.label ??
                  (view.pr !== undefined ? `Pull request #${view.pr}` : viewSession?.name ?? "Session")}
              </span>
            )}
          </h1>
          {context && !setupLocked && (
            <>
              <button className="bar-new" aria-label="New item" title={`Add an item to the project's queue. (${newShortcut(false)})`} onClick={openNewItem}>
                <PlusIcon />
              </button>
              <button className="bar-talk" aria-label="New chat" title={`${TALK_HINT} (${newShortcut(true)})`} onClick={openTalk}>
                <TalkIcon />
              </button>
              <AskMenu production={context.production} busy={busyProjects.has(context.id)} onToggleProduction={() => toggleQuality(context)} />
            </>
          )}
          {chatButton}
          {queueOpenButton}
        </div>
        {!(context && !setupLocked) && <WindowDragStrip />}
        <ColdDialog />
        <SecretDialog />
        {isRemote && <PhoneWelcome />}
        {dialog?.kind === "contexts" && dialogProject && (
          <AddContextsDialog
            projectContexts={dialogProject.project_contexts}
            tab={dialog.tab}
            onAdd={(items, onProgress) => addContexts(dialogProject, items, onProgress)}
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "file" && dialogProject && (
          <FileDialog
            project={dialogProject}
            onAdd={async (path) => {
              try {
                await invoke("add_important_file", { id: dialogProject.id, path });
                await load();
                return null;
              } catch (e) {
                return String(e);
              }
            }}
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "delete" && dialogProject && (
          <DeleteDialog project={dialogProject} onDelete={() => deleteProject(dialogProject.id)} onClose={closeDialog} />
        )}
        {dialog?.kind === "archive" && dialogProject && (
          <ArchiveDialog
            project={dialogProject}
            onArchive={() =>
              mutate("archive_project", { id: dialogProject.id }, () => {
                setDialog(null);
                setSelectedId((s) => (s === dialogProject.id ? null : s));
              })
            }
            onClose={closeDialog}
          />
        )}
        {dialog?.kind === "settings" && dialogProject && (
          <ProjectSettingsDialog
            project={dialogProject}
            busy={busyProjects.has(dialogProject.id)}
            onAccount={(account) => setAccount(dialogProject, account)}
            onPrVisibility={(visibility) => setPrVisibility(dialogProject, visibility)}
            onDependabotPrs={(on, overrides) => setDependabotPrs(dialogProject, on, overrides)}
            onClose={closeDialog}
          />
        )}
        {context && !setupLocked && (
          <AskControls
            name={context.name}
            onTalk={openTalk}
            showShortcut={showShortcuts}
            production={context.production}
            busy={busyProjects.has(context.id)}
            onToggleProduction={() => toggleQuality(context)}
            start={sidebarOpenButton}
            end={queueOpenButton}
          />
        )}
        {setup && !setup.done ? (
          <Setup check={setup.check} onDone={endSetup} />
        ) : presenterHidden ? (
          <HiddenPage />
        ) : selected && !setup ? (
          paneContent()
        ) : (
          <div className="empty">
            <p>{setup ? "Setup is finished: Harness has everything it needs." : "No project selected."}</p>
            {setup?.check.restart && <p>Quit Harness (⌘Q) and open it again, so it can run what was just installed.</p>}
            {setup && setup.check.backup === null && <BackupOffer choice={null} />}
            {openChat ? (
              <>
                <p className="muted">Pick a project in the chat.</p>
                <button onClick={openChat}>Open the chat</button>
              </>
            ) : (
              <p className="muted">
                Pick a project from the sidebar, or use <strong>New project</strong> to create one.
              </p>
            )}
          </div>
        )}
        {/* Inert under an open drawer, so a terminal cannot take focus (and open the keyboard) behind it. */}
        <div className="panes" inert={(queueOpen && queueLayout.matches) || (navOpen && phoneLayout.matches)}>
          {terminals.map((t) => (
            <SessionTerminal key={t} tmuxSession={t} shown={!setup && (paneTerminal ? paneTerminal === t : briefId === null && !archivedItem && viewRow?.tmux === t && view?.pr === undefined && view?.file === undefined && view?.artifact === undefined && view?.issue === undefined && view?.ticketIssue === undefined && view?.jiraIssue === undefined && view?.run === undefined && view?.timer === undefined && !view?.metrics)} onLink={openTerminalLink} />
          ))}
          {/* A queue worker or conversation runs in a tmux session of its own, which no row attaches. */}
          {paneTerminal && !terminals.includes(paneTerminal) && (
            <SessionTerminal key={`pane:${paneTerminal}`} tmuxSession={paneTerminal} shown={!setup} onLink={openTerminalLink} />
          )}
        </div>
      </main>
  );
}
