import { HelpTip } from "../HelpTip";
import { HELP_LINKS } from "../helpLinks";
import { LinkingCode } from "../inbox/LinkingCode";
import { isRemote } from "../transport";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { MutedConversations } from "./MutedConversations";
import { TelegramApiCredentials } from "./telegram/TelegramApiCredentials";
import { TelegramPasswordForm } from "./telegram/TelegramPasswordForm";
import { SettingsRow } from "./window/SettingsRow";

const SCAN_STEPS = ["Open Telegram on the phone.", "Go to Settings, then Devices.", "Tap Link Desktop Device and scan this code."];

// The Settings page for Telegram: the API ID and API hash Telegram asks of every program, signing in with a QR code and
// the account's two-step password, and its muted chats.
export function TelegramSettings({ showConnected }: { showConnected: (linked: boolean) => void }) {
  return (
    <>
      <MessagingAccountCard
        service="telegram"
        help={
          <HelpTip about="Telegram" links={[HELP_LINKS.telegramApiId]}>
            <p>Telegram lets a program sign in only with an API ID and API hash of your own. To get them:</p>
            <ol>
              <li>Sign in at my.telegram.org with your phone number.</li>
              <li>Open API development tools.</li>
              <li>Fill in the form: any app title and short name will do.</li>
              <li>Copy the App api_id and App api_hash into the fields here.</li>
            </ol>
            <p>Harness keeps the hash in this Mac's Keychain. Direct chats and groups open tabs; channels do not.</p>
          </HelpTip>
        }
        before={isRemote ? <SettingsRow name="Chats and groups" note="Sign in on the Mac" /> : <TelegramApiCredentials />}
        linkLabel="Sign in to Telegram"
        keeper="Telegram"
        linking={(status) =>
          status.state === "password" ? (
            <TelegramPasswordForm hint={status.password_hint} />
          ) : (
            status.code && <LinkingCode code={status.code} label="QR code for signing in to Telegram" steps={SCAN_STEPS} />
          )
        }
        showConnected={showConnected}
      />
      <MutedConversations service="telegram" />
    </>
  );
}
