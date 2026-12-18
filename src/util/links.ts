import { invoke } from "../transport";

// An xterm in `el` that refits whenever `el` changes size, including when it is unhidden.
// The address agents write a queue item's number as (queue.rs QUEUE_LINK); http(s), since xterm drops other schemes.
export const QUEUE_LINK = "https://harness.invalid/queue/";
export const QUEUE_LINK_EVENT = "harness-queue-link";
// A GitHub pull request's address; [1] is the repository ("owner/name"), [2] the number.
export const PR_LINK = /^https:\/\/github\.com\/([\w.-]+\/[\w.-]+)\/pull\/(\d+)(?:[/?#]|$)/;
export const PR_LINK_EVENT = "harness-pr-link";
// A queue item's agent opened from outside App, in the middle pane as its sidebar row opens it: its conversation or
// terminal, not its brief. `project`: the item's project, for an item the queue has not listed yet, as just after it starts.
export const AGENT_LINK_EVENT = "harness-agent-link";
export type AgentLink = { item: number; project?: string };
export const openAgent = (item: number, project?: string) => dispatchEvent(new CustomEvent<AgentLink>(AGENT_LINK_EVENT, { detail: { item, project } }));
// A link clicked outside App: a queue item link goes to App, which opens the item's brief; a pull request link goes to
// App, which opens it in the pull request view when a folder here is a checkout of its repository; anything else, or
// any link with `browser` (a Cmd-click), opens in the browser.
export function openLink(url: string, browser = false) {
  if (!browser && url.startsWith(QUEUE_LINK)) dispatchEvent(new CustomEvent(QUEUE_LINK_EVENT, { detail: url }));
  else if (!browser && PR_LINK.test(url)) dispatchEvent(new CustomEvent(PR_LINK_EVENT, { detail: url }));
  else invoke("open_url", { url }).catch(() => {});
}
