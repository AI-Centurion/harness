// The many-pull-requests scenario: busy-queue with one more project, Shop, selected, whose three repositories have a
// pull request in every state the sidebar's list draws, two sets that change the same files, a stack and a branch
// that two repositories share.
import type { Project, PullRequest, QueueItem } from "../util";
import { makeItem, makePr, makeProject } from "./fixtures";

export const SHOP_PROJECT_ID = "shop";
const WEBSITE = "/Users/me/workspace/shop-website";
const PAYMENTS = "/Users/me/workspace/payments-service";
const DEPLOYMENT = "/Users/me/workspace/shop-deployment";

export const shopProject = (): Project =>
  makeProject(SHOP_PROJECT_ID, "Shop", { project_contexts: [WEBSITE, PAYMENTS, DEPLOYMENT].map((path) => ({ path, tmux_session: null })), queue: 3 });

const shopPr = (folder: string, number: number, headRefName: string, title: string, files: string[], over: Partial<PullRequest> = {}) =>
  makePr(number, { title, headRefName, baseRefName: "main", url: `https://github.com/acme/${folder.split("/").pop()}/pull/${number}`, mine: true, state: "OPEN", mergeable: "MERGEABLE", files, ...over });

const waiting = { readyToMerge: false };
const failed: PullRequest["checks"] = { state: "failed", failing: ["test", "lint"] };

export const shopPullRequests = (): Record<string, PullRequest[]> => ({
  [WEBSITE]: [
    shopPr(WEBSITE, 214, "add-proxy-options", "feat: add options for the proxy", ["vercel.json", "src/proxy.ts"]),
    shopPr(WEBSITE, 213, "default-folder-to-collections", "feat: use Collections as the default folder", ["vercel.json"]),
    shopPr(WEBSITE, 215, "proxy-timeout", "feat: time out slow proxy calls", ["src/timeout.ts"], { baseRefName: "add-proxy-options", ...waiting, checks: failed }),
    shopPr(WEBSITE, 216, "proxy-docs", "docs: describe the proxy", ["docs/proxy.md"], { baseRefName: "add-proxy-options", state: "MERGED", ...waiting }),
    shopPr(WEBSITE, 209, "guides-index-pages", "feat: add index pages to the guides", ["guides/index.md"], { ...waiting, mergeable: "CONFLICTING", checks: failed, lacksScreenshots: true }),
    shopPr(WEBSITE, 208, "larger-product-photos", "feat: show larger product photos", ["src/photos.tsx"], { ...waiting, lacksScreenshots: true }),
  ],
  [PAYMENTS]: [
    shopPr(PAYMENTS, 71, "refund-emails", "feat: email the buyer about a refund", ["src/refunds.ts", "src/emails.ts"], { ...waiting, awaitingReview: true }),
    shopPr(PAYMENTS, 70, "partial-refunds", "feat: refund part of an order", ["src/refunds.ts"], { ...waiting, checks: { state: "pending", failing: [], running: ["test"] } }),
    shopPr(PAYMENTS, 68, "email-templates", "feat: move the emails to templates", ["src/emails.ts"], { ...waiting, isDraft: true }),
    shopPr(PAYMENTS, 66, "dependabot/npm_and_yarn/services/checkout/minimatch-11.0.31", "chore(deps): bump minimatch to 11.0.31", ["package.json"], { ...waiting, checks: failed }),
    shopPr(PAYMENTS, 65, "document-proxy-setup", "docs: describe how to set up the proxy", ["README.md"], { ...waiting, mergeStateStatus: "BLOCKED", mergeBlock: "workflow_scope" }),
  ],
  [DEPLOYMENT]: [
    shopPr(DEPLOYMENT, 4108, "document-proxy-setup", "docs: describe how to set up the proxy", ["README.md"], { ...waiting, mergeStateStatus: "BLOCKED", mergeBlock: "rule" }),
    shopPr(DEPLOYMENT, 4101, "rotate-certificates", "chore: rotate the certificates", ["certificates.yml"]),
  ],
});

const onPullRequest = { project_id: SHOP_PROJECT_ID, worker_started: true, agent_kind: "terminal", category: "feature", size: "small" } as const;

export const shopItems = (): QueueItem[] => [
  makeItem({ ...onPullRequest, id: 901, state: "working", name: "default-folder", description: "Use Collections as the default folder", branch: "default-folder-to-collections", pr_number: 213, pr_folder: WEBSITE, agent_number: 1, agent_name: "warm-finch", worker_pane: "%21", agent_working: false }),
  // Mid-turn on a pull request that is otherwise ready, which so is not ready to merge.
  makeItem({ ...onPullRequest, id: 902, state: "working", name: "rotate-certificates", description: "Rotate the certificates", branch: "rotate-certificates", pr_number: 4101, pr_folder: DEPLOYMENT, agent_number: 2, agent_name: "tidy-mole", worker_pane: "%22", agent_working: true, step: "Running the tests" }),
  makeItem({ ...onPullRequest, id: 903, state: "talking", name: "server-test", description: "The internal server works now, test it again", worker_pane: "%23", agent_working: false }),
];
