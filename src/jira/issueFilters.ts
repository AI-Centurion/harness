import { type JiraProject } from "./jira";

// Which issues of a Jira project the sidebar lists (IssueFilters in harness-core/src/jira/filters.rs). An empty field
// filters nothing; an issue must match all the others.
export type IssueFilters = {
  epic_key: string;
  // The epic's title when it was picked.
  epic_title: string;
  search_term: string;
  label: string;
  jql: string;
};

export type FilteredJiraProject = JiraProject & { filters: IssueFilters };

export const NO_FILTERS: IssueFilters = { epic_key: "", epic_title: "", search_term: "", label: "", jql: "" };

// The filters in one line; empty without any.
export const filtersText = ({ epic_key, epic_title, search_term, label, jql }: IssueFilters) =>
  [epic_key && `Epic: ${epic_key} ${epic_title}`, search_term && `Text: ${search_term}`, label && `Label: ${label}`, jql && `JQL: ${jql}`].filter(Boolean).join(" · ");
