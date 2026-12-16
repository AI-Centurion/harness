import { type Project, type QueueCall, type QueueItem } from "../util";

// Moves the item to another of the user's live projects.
export function MoveToProject({ item, projects, call, busy, onMoved }: { item: QueueItem; projects: Project[]; call: QueueCall; busy: boolean; onMoved: () => void }) {
  return (
    <select aria-label="Move to project" value="" disabled={busy} onChange={async (e) => (await call("move_queue_item_to_project", { id: item.id, project: e.target.value })) && onMoved()}>
      <option value="" disabled>
        Move to project…
      </option>
      {projects
        .filter((p) => !p.archived && p.id !== item.project_id)
        .map((p) => (
          <option key={p.id} value={p.id}>
            {p.name}
          </option>
        ))}
    </select>
  );
}
