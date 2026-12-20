import { useSyncExternalStore } from "react";
import { type View } from "../util";
import { GitHubIcon } from "../icons";
import { Group } from "../project/Group";
import { FileButton } from "../project/FileButton";
import { usePolls } from "../project/usePolls";
import { droppedVersion, isDropped, type IssueRow, subscribeDropped } from "./issues";

type IssuesGroupProps = {
  project: string;
  // owner/name of each project context folder that is a GitHub repository.
  folderRepos: Record<string, string>;
  open: boolean;
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
};

// One folder per repository, so a repository checked out twice lists its issues once.
const repoFolders = (folderRepos: Record<string, string>) =>
  Object.entries(folderRepos).filter(([, repo], i, all) => all.findIndex(([, r]) => r === repo) === i);

// The open issues labelled `triage` of the project's GitHub repositories, polled as often as the pull requests.
export function IssuesGroup({ project, folderRepos, open, rowKey, view, onView }: IssuesGroupProps) {
  const folders = repoFolders(folderRepos);
  const [lists, fetches, busy] = usePolls<IssueRow[]>("list_issues", folders.map(([cwd]) => cwd), open, 5000);
  useSyncExternalStore(subscribeDropped, droppedVersion);
  if (!folders.length) return null;
  const blocks = folders.map(([cwd, repo]) => {
    const answer = lists[cwd];
    return { cwd, repo, error: typeof answer === "string" ? answer : null, rows: Array.isArray(answer) ? answer.filter((i) => !isDropped(i.url)) : [] };
  });
  const known = folders.every(([cwd]) => cwd in lists);
  const multi = folders.length > 1;
  return (
    <Group project={project} text="GH Issues" icon={<GitHubIcon />} fetches={fetches} busy={busy} count={known ? blocks.reduce((n, b) => n + b.rows.length, 0) : undefined}>
      <ul>
        {blocks.flatMap((b) => [
          multi && (
            <li key={`h${b.repo}`} className="file-context">
              {b.repo}
            </li>
          ),
          b.error && (
            <li key={`e${b.repo}`} className="error">
              {b.error}
            </li>
          ),
          ...b.rows.map((i) => (
            <li key={`${b.cwd} ${i.url}`} title={i.url}>
              <FileButton
                label={`#${i.number} ${i.title}`}
                nested={multi}
                current={view?.session === rowKey && view.issue === i.number && view.cwd === b.cwd}
                onOpen={() => onView({ session: rowKey, issue: i.number, cwd: b.cwd, label: i.title })}
              />
            </li>
          )),
        ])}
      </ul>
    </Group>
  );
}
