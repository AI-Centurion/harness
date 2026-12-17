import type { MutableRefObject, ReactNode } from "react";
import { invoke, isRemote } from "../transport";
import { pickSoleTarget } from "../waiting";
import { focusMessageBox, type Persona, type Project, type PullRequest, type Row, SIDEBAR_BREAKS, useRefocus, type View, workPersonas } from "../util";
import { QrIcon } from "../icons";
import { AccountUsageRows, Updates } from "../about";
import { BreakAlert, HandsOnTime, NewPluginAlert, SettingsDialog } from "../settings";
import { PairPhoneDialog } from "../phone";
import { NameField, ProjectRow } from "../project";
import { ResizeHandle } from "./ResizeHandle";
import type { Adds, Mutate, Setter } from "./types";
import type { Open, useQueueState } from "./useQueueState";
import type { usePhoneDrawers } from "./usePhoneDrawers";
import { AGENT_LINE, type useProjectDrag } from "./useProjectDrag";
import type { useWaiting } from "./useWaiting";
import type { useSessions } from "./useSessions";

type D = ReturnType<typeof usePhoneDrawers>;
type Q = ReturnType<typeof useQueueState>;
type PD = ReturnType<typeof useProjectDrag>;
type W = ReturnType<typeof useWaiting>;
type S = ReturnType<typeof useSessions>;

// The faded line under a project's name, short, and the full sentence for its tooltip: its fixed account; none on
// Automatic or the main login.
function accountTag(project: Project): [string, string] | null {
  if (project.automatic || !project.account) return null;
  const provider = project.account_kind === "deepseek" ? "DeepSeek" : "Claude";
  return [project.account, `On the ${provider} account ${project.account}`];
}
// The agent work line among the projects: only those above it get agents. It drags like a project's name.
function AgentLine({ dragClass }: { dragClass: string | undefined }) {
  return (
    <li
      className={dragClass ? `agent-line ${dragClass}` : "agent-line"}
      data-id={AGENT_LINE}
      title="Only the projects above this line get agents. Drag it, or drag a project across it."
    >
      <span className="agent-line-label">agent work line</span>
    </li>
  );
}

export const isMac = navigator.platform.startsWith("Mac");
const SETTINGS_SHORTCUT = isMac ? "⌘," : "Ctrl+,";

// The sidebar: projects and sessions, a drawer on the phone; then its resize handle and the drawer's backdrop.
export function Sidebar({ setupLocked, sidebarRef, closeNav, navOpen, sidebarWidth, setSidebarWidth, creating, setCreating, mutate, stopCreating, newFocus, openAssistant, loadError, projectError, collapsedFailed, seenError, projectList, dragStart, setDrag, dropIndex, endDrag, drag, dragged, dropProject, dragClass, entries, active, archived, busyProjects, toggleAutomatic, context, projectRows, waiting, unread, waitingTargets, selectedId, setSelectedId, view, setView, restoreView, viewLoading, briefId, setBriefId, setShowBrief, briefNext, beforeMetrics, workerRows, agentCounts, endWorker, renameWorker, onPrs, prHere, setDialog, adds, removePath, load, relevantPrsOnly, setRelevantPrsOnly, setPersonas, sessionsFetches, sessionsBusy, archivedOpen, setArchivedOpen, pairOpen, setPairOpen, unarchiveError, unarchive, settingsOpen, setSettingsOpen, chatFocus = null }: {
  setupLocked: boolean;
  sidebarRef: D["sidebarRef"];
  closeNav: D["closeNav"];
  navOpen: boolean;
  sidebarWidth: number;
  setSidebarWidth: D["setSidebarWidth"];
  creating: boolean;
  setCreating: Setter<boolean>;
  mutate: Mutate;
  stopCreating: () => void;
  newFocus: ReturnType<typeof useRefocus>;
  openAssistant: () => Promise<void>;
  loadError: string | null;
  projectError: string | null;
  collapsedFailed: string | null;
  seenError: W["seenError"];
  projectList: PD["projectList"];
  dragStart: PD["dragStart"];
  setDrag: PD["setDrag"];
  dropIndex: PD["dropIndex"];
  endDrag: PD["endDrag"];
  drag: PD["drag"];
  dragged: PD["dragged"];
  dropProject: PD["dropProject"];
  dragClass: PD["dragClass"];
  entries: PD["entries"];
  active: Project[];
  archived: Project[];
  // The ids of projects with a command running, and the command; their controls are disabled until it ends.
  busyProjects: ReadonlyMap<string, string>;
  toggleAutomatic: (p: Project) => void;
  context: Project | undefined;
  projectRows: (p: Project) => Row[];
  waiting: W["waiting"];
  unread: W["unread"];
  waitingTargets: W["waitingTargets"];
  selectedId: string | null;
  setSelectedId: Setter<string | null>;
  view: View | null;
  setView: Setter<View | null>;
  restoreView: (id: string) => void;
  viewLoading: MutableRefObject<string | null>;
  briefId: Q["briefId"];
  setBriefId: Q["setBriefId"];
  setShowBrief: Q["setShowBrief"];
  briefNext: Q["briefNext"];
  beforeMetrics: Q["beforeMetrics"];
  workerRows: Q["workerRows"];
  agentCounts: Q["agentCounts"];
  endWorker: Q["endWorker"];
  renameWorker: Q["renameWorker"];
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  prHere: W["prHere"];
  setDialog: Setter<Open["dialog"]>;
  adds: Adds;
  removePath: (p: Project, path: string) => Promise<string | null>;
  load: S["load"];
  relevantPrsOnly: boolean;
  setRelevantPrsOnly: Setter<boolean>;
  setPersonas: Setter<Persona[] | null>;
  sessionsFetches: number;
  sessionsBusy: boolean;
  archivedOpen: boolean;
  setArchivedOpen: Setter<boolean>;
  pairOpen: boolean;
  setPairOpen: Setter<boolean>;
  unarchiveError: { id: string; message: string } | null;
  unarchive: (id: string) => Promise<void>;
  settingsOpen: boolean;
  setSettingsOpen: Setter<boolean>;
  // The chat whose tab is open (chat.tsx): only its projects show, and they do not drag, until it is minimised.
  chatFocus?: { title: string; projects: string[] } | null;
}) {
  // Opens a project's metrics, or with `global` every project's, remembering the page to go back to on Close.
  function showMetrics(global: boolean) {
    if (!view?.metrics) beforeMetrics.current = { project: selectedId, view };
    setView({ session: view?.session ?? "project", metrics: true, ...(global && { global }) });
    closeNav();
  }

  // Runs a command that changes a project, then loads the projects again; resolves to its error message, or null.
  async function callAndLoad(cmd: string, args: Record<string, unknown>) {
    try {
      await invoke(cmd, args);
      await load();
      return null;
    } catch (e) {
      return String(e);
    }
  }

  return (
    <>
      <aside
        id="nav"
        className={setupLocked ? "sidebar setup-locked" : "sidebar"}
        ref={sidebarRef}
        tabIndex={-1}
        aria-label="Projects and sessions"
        onKeyDown={(e) => {
          // Fields, lists and menus in the drawer take Escape first (they preventDefault); a dialog closes itself.
          if (e.key === "Escape" && !e.defaultPrevented && !(e.target as Element).closest("dialog")) closeNav();
        }}
      >
        {/* While setup runs, all but the update check is inert: no clicks, no keyboard focus. */}
        <div className="sidebar-top" inert={setupLocked}>
          {creating ? (
            <NameField
              id="new-project"
              label="New project name"
              onSubmit={(name) =>
                mutate("create_project", { name }, (p) => {
                  setSelectedId(p.id);
                  stopCreating();
                })
              }
              onCancel={stopCreating}
            />
          ) : (
            <>
              <button ref={newFocus.ref} className="new" onClick={() => setCreating(true)}>
                New project
              </button>
              <button className="meta-open" title="Perform workspace actions, report bugs, ask for features." onClick={openAssistant}>
                Meta
              </button>
            </>
          )}
        </div>
        {loadError && <p className="error">{loadError}</p>}
        {projectError && <p className="error">{projectError}</p>}
        {collapsedFailed && <p className="error">{collapsedFailed}</p>}
        {seenError && <p className="error">{seenError}</p>}
        {chatFocus && <p className="chat-focus muted">Projects in {chatFocus.title}. Minimise the chat to see them all.</p>}
        <ul
          ref={projectList}
          className="list"
          aria-label="Projects"
          inert={setupLocked}
          // Pointer events, not HTML drag and drop: Tauri's window takes drag events for dropped files.
          onPointerDown={(e) => {
            const target = e.target as Element;
            const li = target.closest(".row-main .name")?.closest("li.row[data-id]") ?? target.closest("li.agent-line");
            if (e.button !== 0 || !li || chatFocus) return;
            const start: NonNullable<typeof dragStart.current> = { id: li.getAttribute("data-id")!, y: e.clientY };
            const list = e.currentTarget;
            const pointer = e.pointerId;
            if (e.pointerType !== "mouse")
              start.timer = setTimeout(() => {
                start.live = true;
                list.setPointerCapture(pointer);
                setDrag({ id: start.id, to: dropIndex(list, start.y) });
              }, 300);
            dragStart.current = start;
          }}
          onPointerMove={(e) => {
            const start = dragStart.current;
            if (start && !(e.buttons & 1)) return endDrag(); // released outside the list before the drag began
            if (!start || (!drag && Math.abs(e.clientY - start.y) < 5)) return;
            if (!drag && start.timer) return endDrag(); // a finger moved before the long press: it scrolls
            if (!drag) e.currentTarget.setPointerCapture(e.pointerId);
            setDrag({ id: start.id, to: dropIndex(e.currentTarget, e.clientY) });
          }}
          onPointerUp={() => {
            dragged.current = !!drag;
            setTimeout(() => (dragged.current = false));
            dropProject();
          }}
          onPointerCancel={endDrag}
          // The click that ends a drag does not open the project.
          onClickCapture={(e) => {
            if (dragged.current) e.stopPropagation();
          }}
          // Android's long press opens the project's menu; not while it drags the project.
          onContextMenuCapture={(e) => {
            if (dragStart.current?.live) (e.preventDefault(), e.stopPropagation());
          }}
        >
          {entries.map((id, i) => {
            if (id === AGENT_LINE)
              return chatFocus ? null : <AgentLine key={id} dragClass={dragClass(i)} />;
            const p = active.find((p) => p.id === id)!;
            return chatFocus && !chatFocus.projects.includes(p.id) ? null : (
              <ProjectRow
                key={p.id}
                dragClass={dragClass(i)}
                project={p}
                selected={p.id === context?.id}
                rows={projectRows(p)}
                waiting={waiting(p)}
                unread={unread(p)}
                onSelect={() => {
                  // Selecting another project replaces the old one's page, brief and terminal with its own last view.
                  if (p.id === selectedId) return;
                  const target = pickSoleTarget(waitingTargets(p), [...unread(p)]);
                  setSelectedId(p.id);
                  if (target === null) {
                    setView(null);
                    restoreView(p.id);
                    return;
                  }
                  // Not the project's last view: a restore still loading would replace the target.
                  viewLoading.current = null;
                  if (typeof target === "number") {
                    // The selection change closes the brief unless it is the next one.
                    briefNext.current = target;
                    setBriefId(target);
                    setShowBrief(false);
                    setView(null);
                  } else {
                    setView(target);
                    if (target.pr === undefined) focusMessageBox();
                  }
                  closeNav();
                }}
                view={p.id === selectedId ? view : null}
                onPrs={onPrs}
                prHere={(cwd, pr) => prHere(p.id, cwd, pr)}
                workers={p.id === context?.id ? workerRows : undefined}
                agents={agentCounts.get(p.id)}
                openWorker={briefId}
                onEndWorker={endWorker}
                onRenameWorker={renameWorker}
                onWorker={(id) => {
                  // Closing an open PR, file or artifact resets the brief unless it is the next one.
                  if (view) {
                    briefNext.current = id;
                    setView(null);
                  }
                  setBriefId(id);
                  setShowBrief(false);
                  closeNav();
                }}
                onView={(v) => {
                  setSelectedId(p.id);
                  setView(v);
                  closeNav();
                }}
                onRename={(name) => mutate("rename_project", { id: p.id, name })}
                onArchive={async () => {
                  setDialog({ kind: "archive", id: p.id });
                  return null;
                }}
                onDelete={() => setDialog({ kind: "delete", id: p.id })}
                {...adds(p)}
                onRemoveProjectContext={(path) => removePath(p, path)}
                onAddFile={() => setDialog({ kind: "file", id: p.id })}
                onRemoveFile={(path) => callAndLoad("remove_important_file", { id: p.id, path })}
                onStopServer={(id) => callAndLoad("stop_server", { id })}
                onSettings={() => setDialog({ kind: "settings", id: p.id })}
                onMetrics={() => {
                  showMetrics(false);
                  setSelectedId(p.id);
                }}
                worktreePrsOnly={relevantPrsOnly}
                sessionsFetches={sessionsFetches}
                sessionsBusy={sessionsBusy}
                busy={busyProjects.has(p.id)}
                onToggleAutomatic={() => toggleAutomatic(p)}
                productionQuality={p.production}
                accountTag={accountTag(p)}
              />
            );
          })}
        </ul>
        <section className="archived" inert={setupLocked}>
          <div className="archived-head">
            <button
              className="disclosure"
              aria-expanded={archivedOpen}
              aria-controls="archived-list"
              onClick={() => setArchivedOpen(!archivedOpen)}
            >
              Archived
            </button>
          </div>
          <ul id="archived-list" className="list" hidden={!archivedOpen}>
            {archived.map((p) => (
              <li key={p.id} className="row" aria-busy={busyProjects.has(p.id) || undefined}>
                <div className="row-main">
                  <span className="name">{p.name}</span>
                  <button
                    className="unarchive"
                    disabled={busyProjects.has(p.id)}
                    aria-label={`Unarchive ${p.name}`}
                    aria-describedby={unarchiveError?.id === p.id ? `unarchive-${p.id}-error` : undefined}
                    onClick={() => unarchive(p.id)}
                  >
                    Unarchive
                  </button>
                </div>
                {unarchiveError?.id === p.id && (
                  <p id={`unarchive-${p.id}-error`} className="error">
                    {unarchiveError.message}
                  </p>
                )}
              </li>
            ))}
            {archived.length === 0 && <li className="muted">No archived projects</li>}
          </ul>
        </section>
        {pairOpen && <PairPhoneDialog onClose={() => setPairOpen(false)} />}
        <div className="sidebar-actions" inert={setupLocked}>
          <button className="settings-open" onClick={() => setSettingsOpen(true)}>
            <kbd>{SETTINGS_SHORTCUT}</kbd> Settings
          </button>
          {!isRemote && (
            <button className="pair-open" onClick={() => setPairOpen(true)}>
              <QrIcon /> Pair phone
            </button>
          )}
        </div>
        {settingsOpen && (
          <SettingsDialog onClose={() => setSettingsOpen(false)} onSaved={(s) => {
              setRelevantPrsOnly(s.relevant_prs_only);
              setPersonas(workPersonas(s.personas.personas));
            }} />
        )}
        <AccountUsageRows />
        {!isRemote && <HandsOnTime onOpen={() => showMetrics(true)} />}
        {!isRemote && <BreakAlert />}
        {!isRemote && <NewPluginAlert />}
        <Updates />
      </aside>
      {sidebarWidth > 0 && (
        <ResizeHandle
          label="Sidebar width"
          side="left"
          value={Math.max(sidebarWidth, SIDEBAR_BREAKS.min)}
          min={1}
          max={520}
          floor={SIDEBAR_BREAKS.min}
          set={setSidebarWidth}
          done={() => setSidebarWidth((w) => (w < SIDEBAR_BREAKS.hide ? 0 : Math.max(w, SIDEBAR_BREAKS.min)))}
        />
      )}
      {navOpen && <div className="nav-backdrop" onClick={closeNav} />}
    </>
  );
}
