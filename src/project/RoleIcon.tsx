import type { ComponentType } from "react";
import { GavelIcon, LightbulbIcon, MapIcon, QuestionIcon, SlackIcon, TalkIcon } from "../icons";

// The icon and read-out name of each helper agent role in the System project. A Slack thread's conversation, the
// Slack triager and the voice writer share Slack's mark.
const ROLES: Record<string, [ComponentType<{ label: string }>, string]> = {
  slack: [SlackIcon, "Slack conversation"],
  "slack-triager": [SlackIcon, "Slack triager"],
  "slack-voice": [SlackIcon, "Voice writer"],
  messaging: [TalkIcon, "Messaging or email conversation"],
  judge: [GavelIcon, "Judge"],
  triager: [QuestionIcon, "Triager"],
  "context-mapper": [MapIcon, "Context mapper"],
  "issue-report": [LightbulbIcon, "Issue report"],
};

// The icon for `role`, its name read out and shown on hover; null for none or a role without one.
export function RoleIcon({ role }: { role?: string | null }) {
  const entry = role ? ROLES[role] : undefined;
  if (!entry) return null;
  const [Icon, name] = entry;
  return <Icon label={name} />;
}
