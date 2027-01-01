import { TalkIcon, WhatsappIcon } from "../icons";

// The mark of the messaging service a conversation is in: WhatsApp's, or a speech bubble for texts.
export const ServiceIcon = ({ service }: { service: string }) => (service === "whatsapp" ? <WhatsappIcon /> : <TalkIcon />);
