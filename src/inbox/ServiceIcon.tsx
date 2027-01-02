import { DiscordIcon, EnvelopeIcon, InstagramIcon, LinkedInIcon, MessengerIcon, TalkIcon, TeamsIcon, TelegramIcon, WhatsappIcon } from "../icons";

// The mark of the messaging service a conversation is in: a speech bubble for texts.
export function ServiceIcon({ service }: { service: string }) {
  if (service === "whatsapp") return <WhatsappIcon />;
  if (service === "instagram") return <InstagramIcon />;
  if (service === "messenger") return <MessengerIcon />;
  if (service === "telegram") return <TelegramIcon />;
  if (service === "discord") return <DiscordIcon />;
  if (service === "linkedin") return <LinkedInIcon />;
  if (service === "gmail") return <EnvelopeIcon />;
  if (service === "teams") return <TeamsIcon />;
  return <TalkIcon />;
}
