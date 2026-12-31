import { type SlackProject } from "../slack/types";
import { type ChatProject } from "./types";
import { type SharedChatState } from "./useSharedChat";
import { SharedChat } from "./SharedChat";
import { VotePopup } from "./VotePopup";

// The chat as a drawer from the right, and Back to chat after a link out of it (the phone shows that button only).
// The vote popup shows whether the drawer is open or not.
export function ChatDrawer({ shared, projects, slackProjects, selected, onProject }: { shared: SharedChatState; projects: ChatProject[]; slackProjects: SlackProject[]; selected?: string | null; onProject: (id: string) => void }) {
  return (
    <>
      {shared.open ? (
        <>
          <div className="chat-backdrop" data-follow-allowed onClick={() => shared.setOpen(false)} />
          <SharedChat shared={shared} projects={projects} slackProjects={slackProjects} selected={selected} drawer onProject={onProject} />
        </>
      ) : (
        shared.back && (
          <button className="back-to-chat" onClick={shared.reopen}>
            ‹ Back to chat
          </button>
        )
      )}
      <VotePopup chat={shared.chat} reload={shared.reload} />
    </>
  );
}
