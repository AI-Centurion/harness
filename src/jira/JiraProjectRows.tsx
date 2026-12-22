import { FileButton } from "../project/FileButton";
import { ShowAllButton } from "../project/ShowAllButton";
import { TrashIcon } from "../icons";
import { type JiraIssueList, type JiraIssueRow } from "./jira";

export const ISSUES_PER_PAGE = 50;

// How much of a Jira project is listed: whether issues not assigned to the user show too, and how many of the user's
// and of the others are asked for.
export type Listing = { all: boolean; mine: number; others: number };

// The arguments of `jira_issues` as text, the key its answers are kept under.
export const issueQuery = (code: string, others: boolean, limit: number) => JSON.stringify({ code, others, limit });

type Answers = Record<string, JiraIssueList | string>;
type NewestAnswer = { issues: JiraIssueRow[]; more: boolean; error: string | null };

// The answer for `limit` issues; while a longer list loads, or once it failed, the shorter one before it. Undefined
// until anything arrives.
export function newestAnswer(answers: Answers, code: string, others: boolean, limit: number): NewestAnswer | undefined {
  let error: string | null = null;
  for (let size = limit; size > 0; size -= ISSUES_PER_PAGE) {
    const answer = answers[issueQuery(code, others, size)];
    if (typeof answer === "string") error ??= answer;
    else if (answer) return { ...answer, error };
  }
  return error === null ? undefined : { issues: [], more: false, error };
}

type JiraProjectRowsProps = {
  code: string;
  name: string;
  mine: NewestAnswer | undefined;
  // Undefined too while they are not shown.
  others: NewestAnswer | undefined;
  listing: Listing;
  onListing: (listing: Listing) => void;
  // The address of the issue the main area shows.
  current: string | undefined;
  onOpen: (issue: JiraIssueRow) => void;
  onRemove: () => void;
};

// One Jira project: its name with a remove button, the user's issues, then with "Show all" everyone else's.
export function JiraProjectRows({ code, name, mine, others, listing, onListing, current, onOpen, onRemove }: JiraProjectRowsProps) {
  const removeLabel = `Remove ${name} from this project (nothing changes in Jira)`;
  const rows = (list: NewestAnswer | undefined, loadMore: () => void, loadMoreLabel: string) => (
    <>
      {list?.issues.map((issue) => (
        <li key={issue.url} title={issue.url}>
          <FileButton label={`${issue.key} ${issue.title}`} nested current={current === issue.url} onOpen={() => onOpen(issue)} />
        </li>
      ))}
      {list?.error && <li className="error">{list.error}</li>}
      {list?.more && (
        <li>
          <button className="item file nested muted" aria-label={loadMoreLabel} onClick={loadMore}>
            <span className="label">Load more</span>
          </button>
        </li>
      )}
    </>
  );
  return (
    <>
      <li className="item tree" title={code}>
        <span className="label">{name}</span>
        <button className="remove" aria-label={removeLabel} title={removeLabel} onClick={onRemove}>
          <TrashIcon />
        </button>
      </li>
      {mine && !mine.issues.length && !mine.error && <li className="muted jira-empty">No open issues assigned to you.</li>}
      {rows(mine, () => onListing({ ...listing, mine: listing.mine + ISSUES_PER_PAGE }), `Load more of your issues in ${name}`)}
      {rows(others, () => onListing({ ...listing, others: listing.others + ISSUES_PER_PAGE }), `Load more of the other issues in ${name}`)}
      <ShowAllButton all={listing.all} gap={false} onClick={() => onListing({ ...listing, all: !listing.all })} />
    </>
  );
}
