import { useEffect, useState } from "react";
import { usePolled } from "../chat/useChats";
import { HelpTip } from "../HelpTip";
import { LinkingCode } from "../inbox/LinkingCode";
import type { Conversation } from "../inbox/types";
import { invoke } from "../transport";
import { MessagingAccountCard } from "./MessagingAccountCard";
import { SettingsRows } from "./window/SettingsCard";
import { SettingsRow } from "./window/SettingsRow";

// The Settings tab for the messaging services whose conversations show in Collaborate, and the muted conversations.
// `showState` gets what the list of settings pages says about it.
export function MessagingSettings({ showState }: { showState: (state: string) => void }) {
  const [tick, setTick] = useState({});
  const muted = (usePolled<Conversation[]>("inbox_conversations", {}, tick).value || []).filter((c) => c.muted);
  const [linked, setLinked] = useState<Record<string, boolean>>({});
  const showLinked = (service: string) => (is: boolean) => setLinked((l) => ({ ...l, [service]: is }));
  const count = Object.values(linked).filter(Boolean).length;
  useEffect(() => showState(count > 0 ? `${count} linked` : "Not linked"), [count]);
  const unmute = (conversation: number) => invoke("mute_inbox_conversation", { conversation, muted: false }).finally(() => setTick({}));

  return (
    <>
      <MessagingAccountCard
        name="WhatsApp"
        command="whatsapp"
        before={<SettingsRow name="Use a spare number" note="This link is unofficial, so WhatsApp may ban the number" />}
        ways={[{ label: "Link WhatsApp" }]}
        linking={({ code }) => code && <LinkingCode code={code} label="QR code for linking WhatsApp" steps={["Open WhatsApp on the phone.", "Go to Settings, then Linked devices.", "Tap Link a device and scan this code."]} />}
        showLinked={showLinked("whatsapp")}
      />
      <MessagingAccountCard
        name="Google Messages"
        command="google_messages"
        help={
          <HelpTip about="Google Messages">
            Sign in with the Google account the phone's Google Messages app uses. The sign-in stays on this Mac, and gives Harness access to that account's texts. Google does not offer this link to other apps, so it may stop working.
          </HelpTip>
        }
        before={<SettingsRow name="Texts from an Android phone" note="On the phone: Google Messages, your picture, Device pairing, and sign in there" />}
        ways={[{ label: "Sign in with Google", args: { method: "google" } }, { label: "Use a QR code", args: { method: "qr" } }]}
        linking={({ code, emoji }) =>
          emoji ? (
            <div className="inbox-link">
              <span className="inbox-link-emoji">{emoji}</span>
              <p>Open Google Messages on the phone and tap this emoji.</p>
            </div>
          ) : (
            code && <LinkingCode code={code} label="QR code for pairing Google Messages" steps={["Open Google Messages on the phone.", "Tap your picture, then Device pairing.", "Tap QR code scanner and scan this code."]} />
          )
        }
        showLinked={showLinked("google_messages")}
      />
      {muted.length > 0 && (
        <SettingsRows title="Muted conversations">
          {muted.map((c) => (
            <SettingsRow key={c.id} name={c.name} note="New messages open no tab">
              <button className="close" onClick={() => unmute(c.id)}>
                Unmute
              </button>
            </SettingsRow>
          ))}
        </SettingsRows>
      )}
    </>
  );
}
