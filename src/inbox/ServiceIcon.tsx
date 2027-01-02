import { EnvelopeIcon, InstagramIcon, TalkIcon, WhatsappIcon } from "../icons";
import { isEmailService } from "./types";

// The mark of the messaging service a conversation is in: a speech bubble for texts, an envelope for email.
export function ServiceIcon({ service }: { service: string }) {
  if (service === "whatsapp") return <WhatsappIcon />;
  if (service === "instagram") return <InstagramIcon />;
  if (isEmailService(service)) return <EnvelopeIcon />;
  return <TalkIcon />;
}
