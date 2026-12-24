import { type SlackThread } from "./types";

// A conversation's name as tabs and the sidebar show it: a channel without its leading #, a DM as the other person,
// a group DM as everyone in it. Tabs from before DMs were named that way say "DM with ann" or "Group DM with ann, bob".
export const channelName = (t: SlackThread) => t.channel_name.replace(/^(#|DM with |Group DM with )/, "");

// A tab's name: its conversation's, with " · thread" for a thread of a DM, which sits beside the DM's main tab.
export const tabName = (t: SlackThread) => (t.direct && t.in_thread ? `${channelName(t)} · thread` : channelName(t));

// A conversation as a sentence names it: "#billing", or "the DM with ann".
export const conversationName = (t: SlackThread) => (t.direct ? `the DM with ${channelName(t)}` : t.channel_name);
