import { useEffect, useState, useSyncExternalStore } from "react";
import { createPortal } from "react-dom";
import { invoke } from "../transport";
import { type View } from "../util";
import { JiraIcon } from "../icons";
import { Group } from "../project/Group";
import { usePolls } from "../project/usePolls";
import { AddJiraProjectDialog } from "./AddJiraProjectDialog";
import { type JiraIssueList, jiraListsVersion, type JiraProject, subscribeJiraLists } from "./jira";
import { useJiraAccount } from "./jiraAccount";
import { ISSUES_PER_PAGE, issueQuery, JiraProjectRows, type Listing, newestAnswer } from "./JiraProjectRows";

type JiraGroupProps = {
  project: string;
  open: boolean;
  rowKey: string;
  view: View | null;
  onView: (v: View) => void;
};

// The Jira projects added to the project, each with its issues that are not done. Shown only once Jira is connected.
export function JiraGroup(props: JiraGroupProps) {
  const account = useJiraAccount(props.open);
  return account ? <ConnectedJiraGroup key={account.site} {...props} /> : null;
}

const FIRST_PAGE: Listing = { all: false, mine: ISSUES_PER_PAGE, others: ISSUES_PER_PAGE };

function ConnectedJiraGroup({ project, open, rowKey, view, onView }: JiraGroupProps) {
  const [added, setAdded] = useState<JiraProject[] | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [adding, setAdding] = useState(false);
  // How much of each Jira project is listed, by its code.
  const [listings, setListings] = useState<Record<string, Listing>>({});
  const listing = (code: string) => listings[code] ?? FIRST_PAGE;
  const version = useSyncExternalStore(subscribeJiraLists, jiraListsVersion);

  const load = () => invoke<JiraProject[]>("jira_projects", { project }).then((p) => (setAdded(p ?? []), setError(null)), (e) => setError(String(e)));
  useEffect(() => void (open && load()), [project, open]);

  const queries = (added ?? []).flatMap(({ code }) => {
    const { all, mine, others } = listing(code);
    return [issueQuery(code, false, mine), ...(all ? [issueQuery(code, true, others)] : [])];
  });
  const [answers, fetches, busy] = usePolls<JiraIssueList>("jira_issues", queries, open, 60_000, { argsOf: (query) => JSON.parse(query), reload: version });

  async function remove(code: string) {
    try {
      await invoke("remove_jira_project", { project, code });
      await load();
    } catch (e) {
      setError(String(e));
    }
  }

  const blocks = (added ?? []).map((p) => {
    const { all, mine, others } = listing(p.code);
    return { ...p, mine: newestAnswer(answers, p.code, false, mine), others: all ? newestAnswer(answers, p.code, true, others) : undefined };
  });
  const known = added !== null && blocks.every((b) => b.mine);
  const count = blocks.reduce((n, b) => n + (b.mine?.issues.length ?? 0) + (b.others?.issues.length ?? 0), 0);
  return (
    <>
      <Group
        project={project}
        text="Jira"
        icon={<JiraIcon />}
        fetches={fetches}
        busy={busy}
        count={known ? count : undefined}
        action={
          <button className="add" aria-label="Add a Jira project" title="Add a Jira project" onClick={() => setAdding(true)}>
            +
          </button>
        }
      >
        <ul className="jira-issues">
          {added && !added.length && <li className="muted jira-empty">Add a Jira project with + to list its issues.</li>}
          {error && <li className="error">{error}</li>}
          {blocks.map(({ code, name, mine, others }) => (
            <JiraProjectRows
              key={code}
              code={code}
              name={name}
              mine={mine}
              others={others}
              listing={listing(code)}
              onListing={(next) => setListings((l) => ({ ...l, [code]: next }))}
              current={view?.session === rowKey ? view.jiraIssue : undefined}
              onOpen={(issue) => onView({ session: rowKey, jiraIssue: issue.url, label: `${issue.key} ${issue.title}` })}
              onRemove={() => remove(code)}
            />
          ))}
        </ul>
      </Group>
      {/* In the body, as the sidebar panel's margins would move it off centre. */}
      {adding &&
        createPortal(
          <AddJiraProjectDialog project={project} added={(added ?? []).map((p) => p.code)} onAdded={load} onClose={() => setAdding(false)} />,
          document.body,
        )}
    </>
  );
}
