// The Slack tab's commands: busy-queue starts signed in to a workspace, the other scenarios signed out. Signing in
// answers at once, as if the user allowed Harness on Slack's page.
import type { SlackStatus } from "../settings/SlackSettings";

export const SLACK_WORKSPACE = { team_id: "T0ACME", team: "Acme", url: "https://acme.slack.com/", user_id: "U0ME", user: "me", expires_at: 0 };

export function slackAnswers(signedIn: boolean) {
  let status: SlackStatus = signedIn ? { workspace: SLACK_WORKSPACE, mentions: true } : { workspace: null, mentions: false };
  return {
    slack_status: () => status,
    slack_sign_in: () => (status = { workspace: SLACK_WORKSPACE, mentions: true }),
    slack_cancel_sign_in: () => null,
    slack_sign_out: () => (status = { workspace: null, mentions: false }),
    set_slack_mentions: (a: Record<string, unknown>) => void (status = { ...status, mentions: a.on as boolean }),
  };
}
