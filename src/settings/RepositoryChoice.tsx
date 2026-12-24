// A repository of a project: `owner/name`, the folder it is in, and the project's account whose Claude token its GitHub
// runs can use, null when that account has none. One that is in two projects is listed for each.
export type ProjectRepository = { project_id: string; project_name: string; name: string; folder: string; claude_account: string | null };

type Props = { repositories: ProjectRepository[]; chosen: ProjectRepository | undefined; disabled: boolean; choose: (repository: ProjectRepository) => void };

export function RepositoryChoice({ repositories, chosen, disabled, choose }: Props) {
  if (!chosen) return <p className="muted">None of your projects has a repository on GitHub yet.</p>;
  return (
    <label>
      Repository
      <select value={repositories.indexOf(chosen)} disabled={disabled} onChange={(e) => choose(repositories[Number(e.target.value)])}>
        {repositories.map((r, i) => (
          <option key={i} value={i}>
            {r.name} ({r.project_name})
          </option>
        ))}
      </select>
    </label>
  );
}
