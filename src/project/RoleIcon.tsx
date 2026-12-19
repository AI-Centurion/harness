import type { ReactNode } from "react";
import { GavelIcon, LightbulbIcon, MapIcon, QuestionIcon, SlackIcon } from "../icons";

// The icon of each helper agent role in the System project, with the name read out and shown on hover. A Slack
// thread's conversation, the Slack triager and the voice writer share Slack's mark.
const ROLE_ICONS: Record<string, (label: string) => ReactNode> = {
  slack: (label) => <SlackIcon label={label} />,
  "slack-triager": (label) => <SlackIcon label={label} />,
  "slack-voice": (label) => <SlackIcon label={label} />,
  judge: (label) => <GavelIcon label={label} />,
  triager: (label) => <QuestionIcon label={label} />,
  "context-mapper": (label) => <MapIcon label={label} />,
  "feature-request": (label) => <LightbulbIcon label={label} />,
};

const ROLE_NAMES: Record<string, string> = {
  slack: "Slack conversation",
  "slack-triager": "Slack triager",
  "slack-voice": "Voice writer",
  judge: "Judge",
  triager: "Triager",
  "context-mapper": "Context mapper",
  "feature-request": "Feature request",
};

// The icon for `role`, or null for none or a role without one.
export function RoleIcon({ role }: { role?: string | null }) {
  const icon = role ? ROLE_ICONS[role] : undefined;
  return icon ? <>{icon(ROLE_NAMES[role!])}</> : null;
}
