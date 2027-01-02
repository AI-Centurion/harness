import { EnvelopeIcon, InstagramIcon, SpeechBubbleIcon, TalkIcon, WhatsappIcon } from "../icons";

// The mark of the messaging service a conversation is in: a round speech bubble for iPhone Messages, a square one for
// an Android phone's texts.
export function ServiceIcon({ service }: { service: string }) {
  if (service === "whatsapp") return <WhatsappIcon />;
  if (service === "instagram") return <InstagramIcon />;
  if (service === "gmail") return <EnvelopeIcon />;
  if (service === "iphone_messages") return <SpeechBubbleIcon />;
  return <TalkIcon />;
}
