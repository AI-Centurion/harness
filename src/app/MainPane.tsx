import { type FormEvent, type ReactNode, useEffect, useLayoutEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { invoke, isRemote, poll } from "../transport";
import { type Cold, coldAsk, coldListeners, coldNote, itemTitle, type Persona, phoneLayout, type Project, type Row, SadPanda, type Session, type SetupCheck, SIDEBAR_BREAKS, type View } from "../util";
import { isMac } from "./Sidebar";
import { PlusIcon, QueueIcon, SidebarIcon, TalkIcon } from "../icons";
import { SessionTerminal } from "../terminal";
import { BranchFileDiff, DiffView } from "../diff";
import { AssistantView, LogView } from "../log";
import { Setup } from "../settings";
import { PhoneWelcome } from "../phone";
import { ArchivedItemView, MetricsPane } from "../metrics";
import { BriefView, TALK_HINT } from "../queue";
import { ArchiveDialog, CloudDialog, ConnectDialog, DeleteDialog, FileDialog, FolderDialog, ProjectSettingsDialog, RepoDialog } from "../dialogs";
import { ArtifactView, FileView } from "../files";
import { isReadOnly, useMe } from "../sharing";
import { ReadOnlyChip } from "../readonly";
import type { Adds, Mutate, Setter } from "./types";
import type { Open, useQueueState } from "./useQueueState";
import { queueLayout, type usePhoneDrawers } from "./usePhoneDrawers";
import type { useNotificationTargets } from "./useNotificationTargets";
import type { useSessions } from "./useSessions";

type D = ReturnType<typeof usePhoneDrawers>;
type Q = ReturnType<typeof useQueueState>;
type N = ReturnType<typeof useNotificationTargets>;
type S = ReturnType<typeof useSessions>;

// Cancel comes first, so Enter on opening does not send.
function ColdDialog() {
  const [, render] = useState(0);
  useEffect(() => {
    const l = () => render((n) => n + 1);
    coldListeners.add(l);
    return () => void coldListeners.delete(l);
  }, []);
  const ask = coldAsk;
  return ask && <ColdWarning key={ask.id} cold={ask.cold} answer={ask.answer} />;
}
function ColdWarning({ cold, answer }: { cold: Cold; answer: (send: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const send = useRef(false);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="cold-title" aria-describedby="cold-text" onClose={() => answer(send.current)}>
      <h2 id="cold-title">Send to an idle session?</h2>
      <p id="cold-text">
        {coldNote(cold)} Claude keeps a session's context ready for one hour; after that the whole context is sent and
        paid for again.
      </p>
      <p>Send anyway, or cancel and keep your text.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" onClick={() => dialog.current?.close()}>
          Cancel
        </button>
        <button type="button" className="close" data-primary onClick={() => ((send.current = true), dialog.current?.close())}>
          Send anyway
        </button>
      </div>
    </dialog>
  );
}

// A secret an agent asked for with `harness secret request` (src-tauri/src/secrets.rs). The value goes to the Mac and
// into a file only; it is never shown, and the field is cleared once it is sent.
type SecretRequest = { id: string; name: string; reason: string };
function SecretDialog() {
  const [requests, setRequests] = useState<SecretRequest[]>([]);
  const [saved, setSaved] = useState(false);
  useEffect(() => {
    const load = () => poll<SecretRequest[]>("secret_requests").then(setRequests, () => {});
    load();
    const timer = setInterval(load, 2000);
    return () => clearInterval(timer);
  }, []);
  const first = requests[0];
  if (saved) return <SecretSaved onClose={() => setSaved(false)} />;
  return first ? (
    <SecretPaste
      key={first.id}
      request={first}
      onDone={(sent) => {
        setRequests((r) => r.filter((x) => x.id !== first.id));
        if (sent && isRemote) setSaved(true);
      }}
    />
  ) : null;
}
function SecretPaste({ request, onDone }: { request: SecretRequest; onDone: (sent: boolean) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  const value = useRef<HTMLInputElement>(null);
  const sent = useRef(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  useEffect(() => dialog.current?.showModal(), []);
  async function save(e: FormEvent) {
    e.preventDefault();
    setBusy(true);
    setError(null);
    try {
      await invoke("save_secret", { id: request.id, value: value.current?.value ?? "" });
      sent.current = true;
      dialog.current?.close();
    } catch (err) {
      setError(String(err));
    }
    if (value.current) value.current.value = "";
    setBusy(false);
  }
  return (
    <dialog
      ref={dialog}
      className="connect"
      aria-labelledby="secret-title"
      onClose={() => {
        if (!sent.current) invoke("cancel_secret", { id: request.id }).catch(() => {});
        onDone(sent.current);
      }}
    >
      <h2 id="secret-title">An agent needs a secret: {request.name}</h2>
      <p>{request.reason}</p>
      <p className="muted">
        Harness saves it to a file on the Mac that only your user can read, gives the agent only the file's path, and
        deletes the file within 10 minutes. It never appears in the chat.
      </p>
      <form className="settings-row accounts-form" onSubmit={save}>
        <input ref={value} type="password" aria-label="Secret" placeholder="Paste the secret" autoComplete="off" spellCheck={false} autoFocus />
        <button className="close" type="submit" disabled={busy} data-primary>
          Save
        </button>
        <button type="button" className="close" disabled={busy} onClick={() => dialog.current?.close()}>
          Cancel
        </button>
      </form>
      {error && <p className="error">{error}</p>}
    </dialog>
  );
}
function SecretSaved({ onClose }: { onClose: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => dialog.current?.showModal(), []);
  return (
    <dialog ref={dialog} className="connect" aria-labelledby="secret-saved-title" onClose={onClose}>
      <h2 id="secret-saved-title">Secret sent to the Mac</h2>
      <p>Now clear it from this phone's clipboard: copy some other text, so the secret is not pasted somewhere by mistake.</p>
      <div className="settings-row settings-actions">
        <button type="button" className="close" data-primary onClick={() => dialog.current?.close()}>
          OK
        </button>
      </div>
    </dialog>
  );
}

const QUALITY_HELP =
  "Production adds two rules for new work: keep pull request descriptions short and factual, and attach before and after screenshots of screen changes. Each pull request a queue item opens also gets a ticket of its own at the top of the queue that runs the code clean-up skill (deklonk) on the files it changed. That ticket's pull request merges into the first one's branch, and the first one cannot be merged until it has.";

// Prototype, the drawn switch, Production; the word for the state that is not chosen is muted.
function QualityLabel({ production }: { production: boolean }) {
  return (
    <>
      <span className={production ? "off" : undefined}>Prototype</span>
      <span className="switch" aria-hidden="true" />
      <span className={production ? undefined : "off"}>Production</span>
    </>
  );
}

// onTalk: opens the New chat dialog. busy: a command runs on the project, so the Production switch does nothing until it
// ends; aria-disabled, not disabled, so the switch keeps focus.
type AskProps = { onTalk: () => void; production: boolean; busy: boolean; onToggleProduction: () => void };

// The selected project's name, its Chat button and the Production switch, over every view of the
// project (the phone layout hides all three for AskMenu).
// On wide windows the buttons that reopen a closed sidebar (start) or queue (end) sit on this row too.
function AskControls({ name, onTalk, production, busy, onToggleProduction, start, end }: AskProps & { name: string; start: ReactNode; end: ReactNode }) {
  const readOnly = isReadOnly(useMe());
  return (
    <div className="ask-bar" role="group" aria-label="Chat and production quality">
      {start}
      <strong className="ask-project">{name}</strong>
      {readOnly && <ReadOnlyChip />}
      <button className="ask-open" title={`${TALK_HINT} (${isMac ? "⌘⇧N" : "Ctrl+Shift+N"})`} onClick={onTalk}>
        New chat
      </button>
      <div className="quality-row">
        <button role="switch" className="quality-switch" aria-checked={production} aria-disabled={busy || undefined} aria-label="Production quality" aria-describedby="quality-help-bar" onClick={() => !busy && onToggleProduction()}>
          <QualityLabel production={production} />
        </button>
        <button className="help" aria-label="What does this switch do?" aria-describedby="quality-help-bar">
          ?
        </button>
        <span id="quality-help-bar" role="tooltip" className="tip">
          {QUALITY_HELP}
        </span>
      </div>
      {end}
    </div>
  );
}

// The phone layout's Production switch: a "⋯" button at the right of the top bar. The menu is portalled to the body, as the sticky top bar's stacking context sits under the terminal's layers.
function AskMenu({ production, busy, onToggleProduction }: Pick<AskProps, "production" | "busy" | "onToggleProduction">) {
  const [open, setOpen] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const menu = useRef<HTMLDivElement>(null);
  useLayoutEffect(() => {
    if (!open) return;
    const r = trigger.current!.getBoundingClientRect();
    menu.current!.style.top = `${r.bottom}px`;
    menu.current!.style.right = `${window.innerWidth - r.right}px`;
    menu.current!.querySelector("button")?.focus();
  }, [open]);
  const close = () => {
    setOpen(false);
    trigger.current?.focus();
  };
  return (
    <>
      <button
        ref={trigger}
        className="ask-menu-button"
        aria-label="More"
        aria-haspopup="menu"
        aria-expanded={open}
        onClick={() => setOpen(true)}
      >
        ⋯
      </button>
      {open &&
        createPortal(
          <>
            <div className="menu-backdrop" onClick={close} />
            <div ref={menu} role="menu" aria-label="More" className="menu" onKeyDown={(e) => e.key === "Escape" && close()}>
              {/* Stays open on a flip, so the new state shows. */}
              <button role="menuitemcheckbox" className="quality-switch" aria-checked={production} aria-disabled={busy || undefined} aria-label="Production quality" aria-describedby="quality-help-menu" onClick={() => !busy && onToggleProduction()}>
                <QualityLabel production={production} />
              </button>
              <p id="quality-help-menu" role="none" className="quality-note muted">
                {QUALITY_HELP}
              </p>
            </div>
          </>,
          document.body,
        )}
    </>
  );
}

// The middle of the window: its top bar, the project dialogs, and what is open (paneContent) above the terminals.
export function MainPane({ openChat, chatButton, navButtonRef, navOpen, openNav, setSidebarWidth, queueOpen, openQueue, setQueueWidth, view, setView, viewRow, viewSession, terminals, openTerminalLink, context, selected, setSelectedId, projects, projectRows, setupLocked, setup, openNewItem, openTalk, toggleQuality, busyProjects, setAccount, setDependabotPrs, metricsShown, beforeMetrics, dialog, setDialog, dialogProject, closeDialog, sessions, mutate, load, addRepo, addPath, startCloud, deleteProject, adds, addError, setAddError, assistant, assistantShown, assistantError, openAssistant, assistantTerminal, setAssistantTerminal, paneTerminal, setPaneTerminal, showPane, agentPage, briefId, setBriefId, setShowBrief, briefItem, archivedItem, openWorker, workerAsked, projectWorkers, queueError, setQueueError, queueCall, queueBusy, setDeleteItem, setArchiveItem, personas, startConversation }: {
  // The phone's button that opens the shared chat (chat.tsx), when there is a chat.
  chatButton?: ReactNode;
  // An invited guest's way to the chat, where they pick a project, when no project is shown.
  openChat?: () => void;
  navButtonRef: D["navButtonRef"];
  navOpen: boolean;
  openNav: D["openNav"];
  setSidebarWidth: D["setSidebarWidth"];
  queueOpen: boolean;
  openQueue: D["openQueue"];
  setQueueWidth: D["setQueueWidth"];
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
  setupLocked: boolean;
  setup: { check: SetupCheck; done: boolean } | null;
  openNewItem: Q["openNewItem"];
  openTalk: Q["openTalk"];
  toggleQuality: (p: Project) => void;
  // The ids of projects with a command running, and the command; their controls are disabled until it ends.
  busyProjects: ReadonlyMap<string, string>;
  setAccount: (p: Project, account: string) => Promise<void>;
  setDependabotPrs: (p: Project, on: boolean, overrides: Record<string, boolean>) => Promise<void>;
  metricsShown: boolean;
  beforeMetrics: Q["beforeMetrics"];
  dialog: Open["dialog"];
  setDialog: Setter<Open["dialog"]>;
  dialogProject: Project | undefined;
  closeDialog: () => void;
  sessions: Session[];
  mutate: Mutate;
  load: S["load"];
  addRepo: (p: Project, repo: string) => Promise<string | null>;
  addPath: (p: Project, path: string) => Promise<string | null>;
  startCloud: (p: Project, path: string, text: string) => Promise<string | null>;
  deleteProject: (id: string) => Promise<string | null>;
  adds: Adds;
  addError: { id: string; message: string } | null;
  setAddError: Setter<{ id: string; message: string } | null>;
  assistant: string | null;
  assistantShown: boolean;
  assistantError: string | null;
  openAssistant: () => Promise<void>;
  assistantTerminal: boolean;
  setAssistantTerminal: Setter<boolean>;
  paneTerminal: string | null;
  setPaneTerminal: Setter<string | null>;
  showPane: (pane: string) => Promise<void>;
  agentPage: (log: ReactNode) => ReactNode;
  briefId: Q["briefId"];
  setBriefId: Q["setBriefId"];
  setShowBrief: Q["setShowBrief"];
  briefItem: Q["briefItem"];
  archivedItem: Q["archivedItem"];
  openWorker: Q["openWorker"];
  workerAsked: Q["workerAsked"];
  projectWorkers: Q["projectWorkers"];
  queueError: Q["queueError"];
  setQueueError: Q["setQueueError"];
  queueCall: Q["queueCall"];
  queueBusy: Q["queueBusy"];
  setDeleteItem: Q["setDeleteItem"];
  setArchiveItem: Q["setArchiveItem"];
  personas: Persona[] | null;
  startConversation: (p: Project, text: string, images: string[], model?: string) => Promise<boolean>;
}) {
  function paneContent() {
    // A working item shows its worker's page instead of its brief; an open brief switches when the worker starts.
    if (openWorker?.worker_session_id)
      return agentPage(
        <>
          {openWorker.waiting && (
            <p className="waiting-tree">
              <SadPanda reason={openWorker.waiting} /> Waiting for a working tree: {openWorker.waiting}
            </p>
          )}
          <LogView
            key={`worker-${openWorker.id}`}
            sessionId={openWorker.worker_session_id}
            transcript={openWorker.worker_session_id}
            agent={{ name: itemTitle(openWorker), agentName: openWorker.agent_name, working: openWorker.agent_working, pane: openWorker.worker_pane, persona: openWorker.persona, model: openWorker.model, tokens: openWorker.agent_tokens, contextWindow: openWorker.agent_context_window, asked: openWorker.agent_asked ?? workerAsked }}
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
          error={queueError}
          personas={personas}
          projects={projects}
          call={queueCall}
          running={queueBusy.items.get(briefItem.id)}
          chat={{ error: queueError, onOpen: () => setQueueError(null), onStart: (text, images, model) => startConversation(selected!, text, images, model) }}
          onDelete={() => (setQueueError(null), setDeleteItem(briefItem))}
          onArchive={() => (setQueueError(null), setArchiveItem(briefItem))}
          onMoved={() => setBriefId(null)}
          onPr={(pr, cwd) => (context && setSelectedId(context.id), setView({ session: "project", pr, cwd }))}
        />
      ) : (
        <p className="muted">This item is no longer in the queue.</p>
      );
    if (archivedItem) return <ArchivedItemView key={archivedItem.item.id} {...archivedItem} />;
    if (metricsShown && selected)
      return (
        <MetricsPane
          key={selected.id}
          project={selected}
          onClose={() => {
            const b = beforeMetrics.current;
            beforeMetrics.current = null;
            if (b) setSelectedId(b.project);
            setView(b ? b.view : { session: view!.session });
          }}
        />
      );
    // Nothing in it: no folder and no session running.
    if (selected && !selected.project_contexts.length && projectRows(selected).every((r) => r.project)) {
      const a = adds(selected);
      const id = selected.id;
      return (
        <div className="start">
          <p className="muted">This project is empty. Add something to start:</p>
          <div>
            <button
              onClick={async () => {
                const message = await a.onAddProjectContext();
                setAddError(message ? { id, message } : null);
              }}
            >
              Add project context…
            </button>
            <button onClick={a.onAddRepo}>Add repository…</button>
            <button onClick={a.onConnect}>Add Remote Control session…</button>
            <button onClick={a.onAddCloud}>Add Claude cloud session…</button>
          </div>
          {addError?.id === id && <p className="error">{addError.message}</p>}
        </div>
      );
    }
    if (!viewRow) return <p className="muted">Select a session or agent to show it here.</p>;
    // Only from the view that asked, so a late reply does not move a user who has gone elsewhere.
    const showTerminal = () =>
      setView((v) => (v && view && v.session === view.session && v.pr === view.pr && v.cwd === view.cwd && v.file === view.file ? { session: v.session } : v));
    if (view?.branch !== undefined && view.file !== undefined && view.cwd !== undefined)
      return <BranchFileDiff key={`${view.cwd}\n${view.branch}\n${view.file}`} cwd={view.cwd} branch={view.branch} path={view.file} from={view.from} />;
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
        />
      );
    if (view?.artifact !== undefined) return <ArtifactView url={view.artifact} name={view.label ?? view.artifact} />;
    if (view?.pr !== undefined)
      return view.cwd ? (
        <DiffView
          key={`${view.cwd}#${view.pr}`}
          project={selected!.id}
          name={selected!.name}
          cwd={view.cwd}
          number={view.pr}
          workers={projectWorkers}
          production={selected!.production}
          multi={viewRow.cwds.length > 1}
          chat={{ error: queueError, onOpen: () => setQueueError(null), onStart: (text, images, model) => startConversation(selected!, text, images, model) }}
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
  const sidebarOpenButton = (
    <button className="sidebar-open-button" aria-label="Show sidebar" title="Show sidebar" onClick={() => setSidebarWidth(SIDEBAR_BREAKS.min)}>
      <SidebarIcon />
    </button>
  );
  const queueOpenButton = context && !setupLocked && !metricsShown && (
    <button className="queue-open-button" aria-label={`Queue of ${context.name}`} aria-controls="queue" aria-expanded={queueOpen} onClick={() => (queueLayout.matches ? openQueue() : setQueueWidth(500))}>
      <QueueIcon />
      {context.queue > 0 && <span className="queue-count">{context.queue}</span>}
    </button>
  );

  return (
      <main className="main">
        <div className="main-bar">
          <button
            ref={navButtonRef}
            className="nav-open-button"
            aria-label="Projects and sessions"
            aria-controls="nav"
            aria-expanded={navOpen}
            onClick={openNav}
          >
            ☰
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
              <button className="bar-new" aria-label="New item" title="New item" onClick={openNewItem}>
                <PlusIcon />
              </button>
              <button className="bar-talk" aria-label="New chat" title="New chat" onClick={openTalk}>
                <TalkIcon />
              </button>
              <AskMenu production={context.production} busy={busyProjects.has(context.id)} onToggleProduction={() => toggleQuality(context)} />
            </>
          )}
          {chatButton}
          {queueOpenButton}
        </div>
        {dialog?.kind === "connect" && dialogProject && (
          <ConnectDialog
            sessions={sessions.filter((s): s is Session & { bridgeSessionId: string } => !!s.bridgeSessionId)}
            linked={dialogProject.session_ids}
            onToggle={(sessionId, connected) =>
              mutate("set_project_session", { id: dialogProject.id, sessionId, connected })
            }
            onClose={closeDialog}
          />
        )}
        <ColdDialog />
        <SecretDialog />
        {isRemote && <PhoneWelcome />}
        {dialog?.kind === "repo" && dialogProject && (
          <RepoDialog onAdd={(repo) => addRepo(dialogProject, repo)} onClose={closeDialog} />
        )}
        {dialog?.kind === "folder" && dialogProject && (
          <FolderDialog
            projectContexts={dialogProject.project_contexts}
            onAdd={async (path) => {
              try {
                return await addPath(dialogProject, path);
              } catch (e) {
                return String(e);
              }
            }}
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
        {dialog?.kind === "cloud" && dialogProject && (
          <CloudDialog
            project={dialogProject.id}
            projectContexts={dialogProject.project_contexts}
            onStart={(path, text) => startCloud(dialogProject, path, text)}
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
            onDependabotPrs={(on, overrides) => setDependabotPrs(dialogProject, on, overrides)}
            onClose={closeDialog}
          />
        )}
        {context && !setupLocked && (
          <AskControls
            name={context.name}
            onTalk={openTalk}
            production={context.production}
            busy={busyProjects.has(context.id)}
            onToggleProduction={() => toggleQuality(context)}
            start={sidebarOpenButton}
            end={queueOpenButton}
          />
        )}
        {setup && !setup.done ? (
          <Setup check={setup.check} />
        ) : selected && !setup ? (
          paneContent()
        ) : assistantShown && !setup ? (
          <AssistantView session={assistant} error={assistantError} onRetry={openAssistant} terminal={assistantTerminal} onTerminal={setAssistantTerminal} />
        ) : (
          <div className="empty">
            <p>{setup ? "Setup is finished: Harness has everything it needs." : "No project selected."}</p>
            {setup?.check.restart && <p>Quit Harness (⌘Q) and open it again, so it can run what was just installed.</p>}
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
          {assistant && (
            <SessionTerminal key={`assistant:${assistant}`} tmuxSession={assistant} shown={assistantShown && assistantTerminal && !setup} onLink={openTerminalLink} />
          )}
          {terminals.map((t) => (
            <SessionTerminal key={t} tmuxSession={t} shown={!setup && (paneTerminal ? paneTerminal === t : briefId === null && !archivedItem && viewRow?.tmux === t && view?.pr === undefined && view?.file === undefined && view?.artifact === undefined && !view?.metrics)} onLink={openTerminalLink} />
          ))}
          {/* A queue worker or conversation runs in a tmux session of its own, which no row attaches. */}
          {paneTerminal && !terminals.includes(paneTerminal) && (
            <SessionTerminal key={`pane:${paneTerminal}`} tmuxSession={paneTerminal} shown={!setup} onLink={openTerminalLink} />
          )}
        </div>
      </main>
  );
}
