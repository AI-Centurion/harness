import { EnvelopeIcon, InstagramIcon, TalkIcon, TeamsIcon, TelegramIcon, WhatsappIcon } from "../icons";

// The mark of the messaging service a conversation is in: a speech bubble for texts.
export function ServiceIcon({ service }: { service: string }) {
  if (service === "whatsapp") return <WhatsappIcon />;
  if (service === "instagram") return <InstagramIcon />;
  if (service === "telegram") return <TelegramIcon />;
  if (service === "gmail") return <EnvelopeIcon />;
  if (service === "teams") return <TeamsIcon />;
  return <TalkIcon />;
}
