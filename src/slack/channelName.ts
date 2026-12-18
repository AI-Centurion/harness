import { type SlackThread } from "./types";

// A conversation's name as tabs and the sidebar show it: a channel without its leading #.
export const channelName = (t: SlackThread) => t.channel_name.replace(/^#/, "");
