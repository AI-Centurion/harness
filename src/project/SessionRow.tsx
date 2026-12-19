import { focusMessageBox, phoneLayout, prVisibility, type Row, showsDependabot, type View } from "../util";
import { SessionPanel } from "./SessionPanel";
import { SessionLine } from "./SessionLine";
import { type SharedRowProps } from "./ProjectSessions";
import { RemoveButton } from "./RemoveButton";

// Whether `view` shows row `key` itself, not one of its pull requests, files or artifacts.
const showsRow = (view: View | null, key: string) =>
  view?.session === key && view.pr === undefined && view.file === undefined && view.artifact === undefined;

// A session or folder row under a project: its line, and under it the session's panel while it is open.
// `removable` gives the line a trash button, as in the WORK mockup.
export function SessionRow({ row, open, onHide, removable, ...shared }: SharedRowProps & { row: Row; open: boolean; onHide: () => void; removable?: boolean }) {
  const { project, view } = shared;
  const session = row.session;
  const selected = showsRow(view, row.key);
  return (
    <li>
      <SessionLine
        row={row}
        selected={selected}
        open={open}
        unread={shared.unread}
        // On the phone the row sits in the drawer over its pane, so a tap always goes to the pane.
        onSelect={() => {
          if (open && selected && !phoneLayout.matches) return onHide();
          shared.onView({ session: row.key });
          focusMessageBox();
        }}
        remove={removable && <RemoveButton label="End this conversation" />}
      />
      {session && (
        <SessionPanel
          project={project.id}
          dependabotPrs={(cwd) => showsDependabot(project, cwd)}
          prVisibility={(cwd) => prVisibility(project, cwd)}
          session={session}
          rowKey={row.key}
          cwds={row.cwds}
          open={open}
          sessionsFetches={shared.sessionsFetches}
          sessionsBusy={shared.sessionsBusy}
          view={view}
          onView={shared.onView}
          onPrs={shared.onPrs}
          prHere={shared.prHere}
          unread={shared.unread}
        />
      )}
    </li>
  );
}
