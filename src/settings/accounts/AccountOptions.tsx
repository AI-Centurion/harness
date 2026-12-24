import { HelpTip } from "../../HelpTip";
import { HELP_LINKS } from "../../helpLinks";
import { SettingsRows } from "../window/SettingsCard";
import { SwitchRow } from "../window/SettingsRow";
import { type ClaudeAccounts } from "./useClaudeAccounts";

// What holds for every account: switching between them, and trimming what Claude Code sends.
export function AccountOptions({ claude: { automatic, setAutomatic, trimPrompts, setTrimPrompts, busy } }: { claude: ClaudeAccounts }) {
  return (
    <SettingsRows>
      <SwitchRow
        icon="swap"
        name="Switch accounts automatically"
        help={
          <HelpTip about="automatic account switching" id="automatic-help" links={[HELP_LINKS.usageLimits]}>
            <p>
              Projects run on Main login, move to the next account when one reaches its "Switch at" share, and go back once it is below that again.
            </p>
            <p>With this off, a project's agents run on the account chosen in its settings. A project can turn this on or off for itself.</p>
          </HelpTip>
        }
        describedBy="automatic-help"
        disabled={automatic === null || busy}
        on={automatic ?? true}
        setOn={setAutomatic}
      />
      <SwitchRow
        icon="scissors"
        name="Trim prompts"
        help={
          <HelpTip about="Trim prompts" id="trim-prompts-help">
            <p>
              Sessions on Claude accounts send their requests through Harness, which cuts what Claude Code adds to each one that its agents do not
              use: the reminders of your email address and of commit attribution, Claude Code's memory files, what session-start hooks print, the lists
              of agent types and skills, and the tools for sub-agents, workflows and wake-ups.
            </p>
            <p>
              Switched off, running sessions send their next request whole; sessions started while it is off go straight to Anthropic. DeepSeek
              accounts are never trimmed.
            </p>
          </HelpTip>
        }
        describedBy="trim-prompts-help"
        disabled={trimPrompts === null || busy}
        on={trimPrompts ?? true}
        setOn={setTrimPrompts}
      />
    </SettingsRows>
  );
}
