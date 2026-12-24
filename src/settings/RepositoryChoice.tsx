// A repository of one of the projects: `owner/name` and the folder it is in.
export type ProjectRepository = { name: string; folder: string };

type Props = { repositories: ProjectRepository[]; folder: string; disabled: boolean; choose: (folder: string) => void };

export function RepositoryChoice({ repositories, folder, disabled, choose }: Props) {
  if (!repositories.length) return <p className="muted">None of your projects has a repository on GitHub yet.</p>;
  return (
    <label>
      Repository
      <select value={folder} disabled={disabled} onChange={(e) => choose(e.target.value)}>
        {repositories.map((r) => (
          <option key={r.folder} value={r.folder}>
            {r.name}
          </option>
        ))}
      </select>
    </label>
  );
}
