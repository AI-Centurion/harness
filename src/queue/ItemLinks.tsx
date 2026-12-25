import { type ReactNode } from "react";
import { hasWorker, type QueueItem, workerLocation } from "../util";
import { openItemPr } from "./rowClasses";
import { GITHUB_MARK } from "../icons";
import { isReadOnly, useMe } from "../sharing";
import { cardTarget } from "./cardTargets";
import { openLinkOf, type TicketLink } from "./openTicketLink";
import { type IssueTracker, type RowContext } from "./rowContext";

const ICON = { width: 12, height: 12, viewBox: "0 0 16 16", fill: "currentColor", "aria-hidden": true, className: "queue-brief-icon" } as const;

const LINK_ICONS: Record<TicketLink, ReactNode> = {
  github: (
    <svg {...ICON}>
      <path d={GITHUB_MARK} />
    </svg>
  ),
  jira: (
    <svg {...ICON}>
      <path fillRule="evenodd" d="M8 .5 15.5 8 8 15.5.5 8ZM8 5 5 8l3 3 3-3Z" />
    </svg>
  ),
  brief: (
    <svg {...ICON}>
      <path d="M3 1.75C3 .784 3.784 0 4.75 0h4.586c.464 0 .909.184 1.237.513l2.914 2.914c.329.328.513.773.513 1.237v9.586A1.75 1.75 0 0 1 12.25 16h-7.5A1.75 1.75 0 0 1 3 14.25Zm1.75-.25a.25.25 0 0 0-.25.25v12.5c0 .138.112.25.25.25h7.5a.25.25 0 0 0 .25-.25V6h-2.75A1.75 1.75 0 0 1 8 4.25V1.5Zm6.75.062V4.25c0 .138.112.25.25.25h2.688l-.011-.013-2.914-2.914-.013-.011Z" />
    </svg>
  ),
  agent: (
    <svg {...ICON}>
      <path d="M8 0a.75.75 0 0 1 .75.75V3h3.5c1.243 0 2.25 1.007 2.25 2.25v.25h.25a.75.75 0 0 1 0 1.5H14.5v3.25A2.25 2.25 0 0 1 12.25 12.5h-8.5A2.25 2.25 0 0 1 1.5 10.25V7H1.25a.75.75 0 0 1 0-1.5H1.5v-.25C1.5 4.007 2.507 3 3.75 3h3.5V.75A.75.75 0 0 1 8 0ZM3.75 4.5a.75.75 0 0 0-.75.75v5c0 .414.336.75.75.75h8.5a.75.75 0 0 0 .75-.75v-5a.75.75 0 0 0-.75-.75ZM5.5 6.25a1 1 0 1 1 0 2 1 1 0 0 1 0-2Zm5 0a1 1 0 1 1 0 2 1 1 0 0 1 0-2ZM5 14.5h6a.75.75 0 0 1 0 1.5H5a.75.75 0 0 1 0-1.5Z" />
    </svg>
  ),
  pr: (
    <svg {...ICON}>
      <path d="M1.5 3.25a2.25 2.25 0 1 1 3 2.122v5.256a2.251 2.251 0 1 1-1.5 0V5.372A2.25 2.25 0 0 1 1.5 3.25Zm5.677-.177L9.573.677A.25.25 0 0 1 10 .854V2.5h1A2.5 2.5 0 0 1 13.5 5v5.628a2.251 2.251 0 1 1-1.5 0V5a1 1 0 0 0-1-1h-1v1.646a.25.25 0 0 1-.427.177L7.177 3.427a.25.25 0 0 1 0-.354ZM3.75 2.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm0 9.5a.75.75 0 1 0 0 1.5.75.75 0 0 0 0-1.5Zm8.25.75a.75.75 0 1 0 1.5 0 .75.75 0 0 0-1.5 0Z" />
    </svg>
  ),
};

// Whether the item's agent is on GitHub, or will be: with none started, its text says where.
const agentRunsOnGitHub = (item: QueueItem) => item.agent_on_github || (!item.worker_pane && workerLocation(item.text) === "GitHub");

// An item's brief, agent and pull request, in this order along the foot of its card. One it has none of is disabled; the
// one a click on the card opens carries a green orb, and the one whose content the main pane shows is aria-current,
// which brightens its text. The two may be the same link or different ones. The GitHub and Jira issue it was made from come after the brief, and
// only when it has one. Jira is left out for someone who may only read, who cannot see its issues. Any children come after the
// links.
export function ItemLinks({ item, env, children }: { item: QueueItem; env: RowContext; children?: ReactNode }) {
  const target = cardTarget(item, env.unread);
  const openLink = openLinkOf(item, env.openLink);
  const showsJira = !isReadOnly(useMe()) && !!item.jira_url;
  const issueLink = (key: IssueTracker, label: string) => ({ key, label, enabled: true, open: () => env.onIssue(item, key) });
  const links: { key: TicketLink; label: string; enabled: boolean; open: () => void }[] = [
    { key: "brief", label: "Ticket", enabled: item.state !== "triaging" && item.state !== "failed", open: () => env.onOpen(item.id, true) },
    ...(item.issue_url ? [issueLink("github", "GitHub")] : []),
    ...(showsJira ? [issueLink("jira", "Jira")] : []),
    { key: "agent", label: "Agent", enabled: hasWorker(item) || item.state === "clarify", open: () => env.onOpen(item.id) },
    { key: "pr", label: item.pr_number ? `PR #${item.pr_number}` : "PR", enabled: !!item.pr_number, open: () => openItemPr(item, env.onPr) },
  ];
  return (
    <span className="queue-badges queue-links">
      {links.map(({ key, label, enabled, open }) => (
        <button
          key={key}
          className="queue-brief"
          disabled={!enabled}
          data-target={key === target || undefined}
          aria-current={key === openLink || undefined}
          onClick={(e) => {
            e.stopPropagation();
            open();
          }}
        >
          <span className={key === target ? "link-orb" : "link-orb spare"} title={key === target ? "Opens when you click the item" : undefined} />
          {LINK_ICONS[key === "agent" && agentRunsOnGitHub(item) ? "github" : key]}
          {label}
        </button>
      ))}
      {children}
    </span>
  );
}
