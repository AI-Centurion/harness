import { FileButton } from "../project/FileButton";
import { ShowAllButton } from "../project/ShowAllButton";
import { PencilIcon, TrashIcon } from "../icons";
import { filtersText, type IssueFilters } from "./issueFilters";
import { type JiraIssueList, type JiraIssueRow } from "./jira";

export const ISSUES_PER_PAGE = 50;

// How much of a Jira project is listed: whether issues not assigned to the user show too, and how many of the user's
// and of the others are asked for.
export type Listing = { all: boolean; mine: number; others: number };

// The arguments of `jira_issues` as text, the key its answers are kept under.
export const issueQuery = (code: string, others: boolean, filters: IssueFilters, limit: number) => JSON.stringify({ code, others, filters, limit });

type Answers = Record<string, JiraIssueList | string>;
type NewestAnswer = { issues: JiraIssueRow[]; more: boolean; error: string | null };

// The answer for `limit` issues; while a longer list loads, or once it failed, the shorter one before it. Undefined
// until anything arrives.
export function newestAnswer(answers: Answers, code: string, others: boolean, filters: IssueFilters, limit: number): NewestAnswer | undefined {
  let error: string | null = null;
  for (let size = limit; size > 0; size -= ISSUES_PER_PAGE) {
    const answer = answers[issueQuery(code, others, filters, size)];
    if (typeof answer === "string") error ??= answer;
    else if (answer) return { ...answer, error };
  }
  return error === null ? undefined : { issues: [], more: false, error };
}

type JiraProjectRowsProps = {
  code: string;
  name: string;
  filters: IssueFilters;
  mine: NewestAnswer | undefined;
  // Undefined too while they are not shown.
  others: NewestAnswer | undefined;
  listing: Listing;
  onListing: (listing: Listing) => void;
  // The address of the issue the main area shows.
  current: string | undefined;
  onOpen: (issue: JiraIssueRow) => void;
  onEditFilters: () => void;
  onRemove: () => void;
};

// One Jira project: its name with buttons to filter its issues and to remove it, its filters, the user's issues, then with "Show all" everyone else's.
export function JiraProjectRows({ code, name, filters, mine, others, listing, onListing, current, onOpen, onEditFilters, onRemove }: JiraProjectRowsProps) {
  const filterText = filtersText(filters);
  const filterLabel = `Filter the issues of ${name}`;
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
        <button className="remove" aria-label={filterLabel} title={filterLabel} onClick={onEditFilters}>
          <PencilIcon />
        </button>
        <button className="remove trash" aria-label={removeLabel} title={removeLabel} onClick={onRemove}>
          <TrashIcon />
        </button>
      </li>
      {filterText && (
        <li className="muted issue-filters-text" title={filterText}>
          {filterText}
        </li>
      )}
      {mine && !mine.issues.length && !mine.error && <li className="muted jira-empty">{filterText ? "No open issues assigned to you match the filters." : "No open issues assigned to you."}</li>}
      {rows(mine, () => onListing({ ...listing, mine: listing.mine + ISSUES_PER_PAGE }), `Load more of your issues in ${name}`)}
      {rows(others, () => onListing({ ...listing, others: listing.others + ISSUES_PER_PAGE }), `Load more of the other issues in ${name}`)}
      <ShowAllButton all={listing.all} gap={false} onClick={() => onListing({ ...listing, all: !listing.all })} />
    </>
  );
}
