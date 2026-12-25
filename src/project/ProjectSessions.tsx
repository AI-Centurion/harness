import { prVisibility, type OpenTicketRow, type Project, type PullRequest, type Row, showsDependabot, type View, type Worker } from "../util";
import { type RenameWorker } from "./WorkerRow";
import { SessionPanel } from "./SessionPanel";
import { SessionRow } from "./SessionRow";

export type SharedRowProps = {
  project: Project;
  view: View | null;
  onView: (v: View) => void;
  onPrs: (cwd: string, prs: PullRequest[]) => void;
  // Whether the project lists the pull request (prHere.ts).
  prHere: (cwd: string, pr: PullRequest) => boolean;
  unread: Set<string>;
  sessionsFetches: number;
  sessionsBusy: boolean;
};

// The rows under a project: the project's own lists, then each session or folder row.
export function ProjectSessions({
  rows,
  open,
  workers,
  openTicketRow,
  onWorker,
  onEndWorker,
  onRenameWorker,
  onAddFile,
  onRemoveFile,
  onAddContexts,
  onRemoveProjectContext,
  hidden,
  onHide,
  ...shared
}: SharedRowProps & {
  rows: Row[];
  // Whether the project's list is open.
  open: boolean;
  // The view whose session panel the user hid; any new view (a later click) shows it again.
  hidden: View | null;
  onHide: (v: View | null) => void;
  workers?: Worker[];
  // The open ticket's row, null while no ticket is open.
  openTicketRow?: OpenTicketRow | null;
  onWorker?: (id: number) => void;
  onEndWorker?: (w: Worker) => void;
  onRenameWorker?: RenameWorker;
  onAddFile: () => void;
  onRemoveFile: (path: string) => void;
  onAddContexts: () => void;
  onRemoveProjectContext: (path: string) => void;
}) {
  const { project, view } = shared;
  return (
    <div className="slide" data-open={open} inert={!open}>
      <ul className="sessions">
        {rows.map((r) =>
          // The project's own row has no line of its own: its lists sit under the project's name, open while it is.
          r.project ? (
            <li key={r.key}>
              <SessionPanel
                project={project.id}
                system={project.hidden}
                dependabotPrs={(cwd) => showsDependabot(project, cwd)}
                prVisibility={(cwd) => prVisibility(project, cwd)}
                rowKey={r.key}
                projectContexts={project.project_contexts.map((f) => f.path)}
                onAddContexts={onAddContexts}
                onRemoveProjectContext={onRemoveProjectContext}
                addedFiles={project.files}
                onAddFile={onAddFile}
                onRemoveFile={onRemoveFile}
                cwds={r.cwds}
                open={open}
                sessionsFetches={shared.sessionsFetches}
                sessionsBusy={shared.sessionsBusy}
                view={view}
                onView={shared.onView}
                onPrs={shared.onPrs}
                prHere={shared.prHere}
                unread={shared.unread}
                workers={workers}
                openTicketRow={openTicketRow}
                onWorker={onWorker}
                onEndWorker={onEndWorker}
                onRenameWorker={onRenameWorker}
              />
            </li>
          ) : (
            <SessionRow
              key={r.key}
              row={r}
              open={!!r.session && open && view?.session === r.key && hidden !== view}
              onHide={() => onHide(view)}
              {...shared}
            />
          ),
        )}
      </ul>
    </div>
  );
}
