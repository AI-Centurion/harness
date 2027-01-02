import { type FormEvent, type MouseEvent, useRef, useState } from "react";
import { ResizeHandle } from "../app/ResizeHandle";
import { isMac } from "../app/Sidebar";
import { ChatContextDialog, InviteDialog } from "../dialogs";
import { MicButton, useDictation } from "../dictation";
import { PlusIcon, TalkIcon } from "../icons";
import { AddImageButton, ImageField, useImages, withImages } from "../images";
import { isReadOnly, useMe } from "../sharing";
import { invoke } from "../transport";
import { Fold } from "../queue";
import { type SlackProject } from "../slack/types";
import { QUEUE_LINK, usePhone } from "../util";
import { type ChatInfo, type ChatMessage, type ChatProject } from "./types";
import { useShownPane } from "./shownPane";
import { chatPeople, ownerName, placeholder, tone } from "./people";
import { StartVoteDialog } from "./StartVoteDialog";
import { contextProjects } from "./contextProjects";
import { collaborateLabel, UnreadCount } from "./ChatButton";
import { MIN_HEIGHT, useChatHeight } from "./useChatHeight";
import { useClaudePane } from "./useClaudePane";
import { useHeadGrip } from "./useHeadGrip";
import { type SharedChatState } from "./useSharedChat";
import { MessageField } from "./MessageField";
import { useChatScroll } from "./useChatScroll";
import { ChatTabs } from "./ChatTabs";
import { chatTabList } from "./chatTabList";
import { PeopleButton } from "./PeopleButton";
import { ContextButton } from "./ContextButton";
import { PeopleDialog } from "./PeopleDialog";
import { ChatProjectsDialog } from "./ChatProjectsDialog";
import { EndChatDialog } from "./EndChatDialog";
import { VotePopup } from "./VotePopup";
import { ChatLine } from "./ChatLine";
import { useSlackTabs } from "../slack/SlackTabs";
import { SlackView } from "../slack/SlackView";
import { SlackClaude } from "../slack/SlackClaude";
import { useCommentTabs } from "../comments/CommentTabs";
import { CommentThreadView } from "../comments/CommentThreadView";
import { useInboxTabs } from "../inbox/InboxTabs";
import { ConversationView } from "../inbox/ConversationView";
import { ConversationsDialog } from "../inbox/ConversationsDialog";
import { FollowControls, FollowMeButton } from "../follow/FollowControls";

// `drawer`: a drawer from the right, not under the queue. `projects`: the projects this window knows, to name a chat's
// context and pick a new one. `slackProjects`: the projects a Slack, WhatsApp or text conversation can be about, archived ones too.
// `selected`: the project shown, the context a new chat starts with. `onProject` opens a
// project named in the context. `showShortcut`: show the ⌘⇧C hint in the heading (on a Mac).
export function SharedChat({ shared, projects, slackProjects, selected = null, drawer = false, onProject, showShortcut = true }: { shared: SharedChatState; projects: ChatProject[]; slackProjects: SlackProject[]; selected?: string | null; drawer?: boolean; onProject: (id: string) => void; showShortcut?: boolean }) {
  const me = useMe();
  const phone = usePhone();
  const owner = !isReadOnly(me);
  const shown = useShownPane();
  const { chat, reload } = shared;
  // A picked Slack, comment or messaging tab takes the place of the chat's.
  const slack = shared.slack.current;
  const comment = shared.comments.current;
  const inbox = shared.inbox.current;
  const current = slack || comment || inbox || !shared.chatsOn ? null : shared.current;
  const invites = chat?.invites ?? [];
  const people = chatPeople(me, invites);
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState<string | null>(null);
  // The people dialog: the list of who is in the chat, or the invite dialog opened from it.
  const [peopleDialog, setPeopleDialog] = useState<"list" | "invite" | null>(null);
  // A guest's list of the open chat's projects.
  const [listing, setListing] = useState(false);
  // The context dialog: `new` to start a chat, `edit` to change the open one's projects.
  const [choosing, setChoosing] = useState<"new" | "edit" | null>(null);
  // The list of every WhatsApp and text conversation.
  const [findingConversation, setFindingConversation] = useState(false);
  const [voting, setVoting] = useState<ChatMessage | null>(null);
  // The chat whose end the owner confirms, from its tab's end button (`endButton`, which gets the focus back) or its row's.
  const [ending, setEnding] = useState<ChatInfo | null>(null);
  const endButton = useRef<HTMLButtonElement>(null);
  const { height, setHeight, save } = useChatHeight();
  const open = drawer || shared.fold.open;
  // The Slack, WhatsApp and text conversations with nothing unread whose Claude asks or finished; the heading counts them too.
  const inboxNews = shared.inbox.news;
  const readButWaiting = [...shared.slack.threads.filter((t) => shared.slack.waiting.has(t.id)), ...shared.inbox.tabs.filter((c) => inboxNews.waiting.has(c.id))].filter((t) => t.unread === 0).length;
  const box = useRef<HTMLElement>(null);
  const grip = useHeadGrip(box, shared.fold, setHeight, save);
  const list = useRef<HTMLOListElement>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const dictation = useDictation(field, text, setText, setError);
  // Not kept with the project, as the text is not: a guest would read the owner's.
  const pictures = useImages(field);
  const messages = chat?.messages ?? [];
  const count = messages.length;
  const firstUnread = messages.find((m) => m.id > shared.seenAtOpen && m.author !== me.login)?.id;
  const place = useChatScroll(list, shared.showing && chat && !slack && !comment && !inbox ? chat.chat.id : null, count);
  const showClaude = useClaudePane(slack || inbox, shared.showing);
  const hint = slack || comment || inbox || (!shared.chatsOn && shared.inbox.conversations.length > 0) ? null : emptyHint(current, owner, phone, invites.length > 0 || count > 0);

  async function run(call: () => Promise<unknown>) {
    setBusy(true);
    try {
      await call();
      setError(null);
      reload();
      return true;
    } catch (e) {
      setError(String(e));
      return false;
    } finally {
      setBusy(false);
    }
  }
  const end = (c: ChatInfo) => run(() => invoke("end_chat", { chat: c.id }));
  function closeEnding() {
    if (ending?.id === current?.id) endButton.current?.focus();
    setEnding(null);
  }
  const uninvite = (login: string) => run(() => invoke("remove_invite", { chat: current!.id, login }));
  const forward = (m: ChatMessage) => shown?.pane && run(() => invoke("send_chat_to_claude", { id: m.id, pane: shown.pane }));
  async function send(e: FormEvent) {
    e.preventDefault();
    dictation.cancel();
    if (await run(() => invoke("post_chat", { chat: current!.id, text: withImages(text, pictures.images) }))) {
      setText("");
      pictures.clear();
    }
  }
  // After the link's own handler, not in the capture phase: closing the drawer removes the link, and Chrome then follows
  // it out of the app, as the handler that prevents that never runs.
  function leave(e: MouseEvent) {
    if ((e.target as Element).closest("a")?.getAttribute("href")?.startsWith(QUEUE_LINK)) shared.leave("queue");
  }
  function openProject(id: string) {
    onProject(id);
    if (drawer) shared.leave("pane");
  }
  function started(c: ChatInfo) {
    shared.pick(c.id);
    reload();
  }

  const slackTabs = useSlackTabs({ threads: shared.slack.threads, waiting: shared.slack.waiting, asking: shared.slack.asking, finished: shared.slack.finished, current: slack, projects: slackProjects, onPick: shared.pickSlack, onEnd: (id) => run(() => shared.slack.end(id)), onProjects: shared.slack.setProjects });
  const commentTabs = useCommentTabs({ threads: shared.comments.threads, current: comment, onPick: shared.pickComment, onEnd: (id) => run(() => shared.comments.end(id)) });
  const inboxTabs = useInboxTabs({ tabs: shared.inbox.tabs, current: inbox, news: inboxNews, projects: slackProjects, onPick: shared.pickInbox, onEnd: (id) => run(() => shared.inbox.end(id)), onProjects: shared.inbox.setProjects, onBringIn: shared.inbox.bringIn, onName: shared.inbox.nameContact });
  const chatTabs = chatTabList({
    chats: shared.chatsOn ? shared.list.chats : [],
    current,
    unread: shared.unreadBy,
    projects,
    onPick: shared.pick,
    onRename: owner ? shared.rename : undefined,
    onEnd: owner ? setEnding : undefined,
    controls: current && (
      <>
        <PeopleButton chat={current} count={people.length + 1} onClick={() => setPeopleDialog("list")} />
        <ContextButton all={current.all} named={contextProjects(current, projects)} onClick={owner ? () => setChoosing("edit") : () => setListing(true)} />
        {owner && (
          <button ref={endButton} className="chat-tab-icon chat-end" aria-label={`End ${current.title}`} title="End chat" disabled={busy} onClick={() => setEnding(current)}>
            ×
          </button>
        )}
      </>
    ),
  });

  return (
    <section ref={box} id="chat" className={drawer ? "chat drawer" : "chat"} data-open={open} aria-label="Collaborate" onMouseDown={showClaude} onFocus={showClaude} style={height && !drawer && open ? { height } : undefined}>
      {!drawer && open && <ResizeHandle label="Collaborate height" side="bottom" value={height ?? box.current?.offsetHeight ?? 0} min={MIN_HEIGHT} max={innerHeight - MIN_HEIGHT} set={setHeight} done={save} />}
      <header className="chat-head" {...(drawer ? { "data-tauri-drag-region": true } : grip)}>
        <h2>
          {drawer ? (
            "Collaborate"
          ) : (
            <button aria-expanded={open} aria-controls="chat-body" aria-label={open ? "Collaborate" : collaborateLabel(shared.unreadConversations, shared.slack.anyWaiting || inboxNews.anyWaiting)}>
              Collaborate
              {isMac && showShortcut && <span className="shortcut-hint" aria-hidden="true">⌘⇧C</span>}
              {!open && <UnreadCount n={shared.unreadConversations + readButWaiting} />}
            </button>
          )}
        </h2>
        {open && current && <FollowMeButton />}
        {open && owner && shared.inbox.conversations.length > 0 && (
          <button className="chat-new" title="Find a WhatsApp or text conversation" onClick={(e) => (e.stopPropagation(), setFindingConversation(true))}>
            <TalkIcon /> Messages
          </button>
        )}
        {open && owner && shared.chatsOn && (
          <button className="chat-new" onClick={(e) => (e.stopPropagation(), setChoosing("new"))}>
            <PlusIcon /> New chat
          </button>
        )}
      </header>
      <Fold open={open} id="chat-body">
        <ChatTabs tabs={[...slackTabs.tabs, ...commentTabs, ...inboxTabs.tabs, ...chatTabs]} />
        {current && <FollowControls />}
        {error && (
          <p className="chat-error" role="alert">
            {error}
          </p>
        )}
        {hint && <p className="chat-empty muted">{hint}</p>}
        {slack ? (
          <SlackView thread={slack} messages={shared.slack.messages} firstUnreadTs={shared.slack.firstUnreadTs} onMute={() => run(() => shared.slack.muteSender(slack.id))} />
        ) : comment ? (
          <CommentThreadView thread={comment} comments={shared.comments.comments} firstUnreadId={shared.comments.firstUnreadId} onReply={(text) => shared.comments.reply(comment.id, text)} />
        ) : inbox ? (
          <ConversationView
            key={inbox.id}
            conversation={inbox}
            messages={shared.inbox.messages}
            busy={busy}
            onMute={() => run(() => shared.inbox.mute(inbox.id))}
            onSent={shared.inbox.refresh}
            onBringIn={() => (inbox.projects.length ? run(() => shared.inbox.bringIn(inbox.id)) : inboxTabs.pickProjectsAndBringIn())}
            onUpdate={() => run(() => shared.inbox.update(inbox.id))}
          />
        ) : (
          // Again once a message's image has loaded, as it makes the list taller.
          <ol className="chat-messages" ref={list} onClick={leave} onLoadCapture={place}>
            {messages.map((m) => (
              <ChatLine
                key={m.id}
                m={m}
                tone={tone(m.author, invites)}
                owner={owner}
                ownerName={ownerName(me)}
                shown={shown}
                busy={busy}
                vote={chat?.votes.find((v) => v.message_id === m.id)}
                login={me.login}
                onForward={() => forward(m)}
                onStartVote={() => setVoting(m)}
                firstUnread={m.id === firstUnread}
              />
            ))}
          </ol>
        )}
        {slack && (
          <SlackClaude thread={slack} messages={shared.slack.messages} busy={busy} onBringIn={() => run(() => shared.slack.bringIn(slack.id))} onUpdate={() => run(() => shared.slack.update(slack.id))} onSent={shared.slack.refresh} />
        )}
        {current && (
          <form className="chat-send" data-follow-allowed onSubmit={send} onDragOver={(e) => e.preventDefault()} onDrop={pictures.onDrop}>
            <ImageField state={pictures} disabled={busy} />
            <AddImageButton state={pictures} disabled={busy} />
            <MicButton dictation={dictation} disabled={busy} />
            <MessageField field={field} aria-label="Message" placeholder={placeholder(me, people)} value={text} onChange={(e) => (dictation.cancel(), setText(e.target.value))} onPaste={pictures.onPaste} />
            <button disabled={busy || (!text.trim() && !pictures.ready) || pictures.uploading}>{pictures.uploading ? "Uploading…" : "Send"}</button>
          </form>
        )}
      </Fold>
      {peopleDialog === "list" && current && (
        <PeopleDialog
          title={current.title}
          people={people}
          canInvite={owner && !phone && (current.all || current.projects.length > 0)}
          onRemove={owner ? uninvite : undefined}
          onInvite={() => setPeopleDialog("invite")}
          onClose={() => setPeopleDialog(null)}
        />
      )}
      {peopleDialog === "invite" && current && <InviteDialog chat={current} onClose={() => (setPeopleDialog("list"), reload())} />}
      {listing && current && <ChatProjectsDialog chat={current} named={current.all ? projects : contextProjects(current, projects)} onProject={openProject} onClose={() => setListing(false)} />}
      {choosing && (
        <ChatContextDialog
          chat={choosing === "edit" ? current : null}
          projects={projects}
          start={choosing === "edit" ? current!.projects : selected ? [selected] : []}
          startAll={choosing === "edit" ? current!.all : true}
          onDone={started}
          onClose={() => setChoosing(null)}
        />
      )}
      {slackTabs.dialog}
      {inboxTabs.dialog}
      {findingConversation && <ConversationsDialog conversations={shared.inbox.conversations} onOpen={(id) => void run(() => shared.openInbox(id))} onClose={() => setFindingConversation(false)} />}
      {ending && <EndChatDialog title={ending.title} onEnd={() => end(ending)} onClose={closeEnding} />}
      {voting && <StartVoteDialog m={voting} onStarted={reload} onClose={() => setVoting(null)} />}
      {!drawer && <VotePopup chat={chat} reload={reload} />}
    </section>
  );
}

// What an empty chat says: that there is no chat yet, or, to the owner, the next step to share this one.
function emptyHint(current: ChatInfo | null, owner: boolean, phone: boolean, started: boolean) {
  if (!current) return owner ? "No chats yet. Start one with New chat, about the projects you pick." : "You are not in any chat.";
  if (!owner) return null;
  if (!current.all && !current.projects.length) return "Add a project to the chat to invite people to it. They read only the projects in it.";
  if (started) return null;
  return phone ? "Nobody is invited yet. Invite people from Harness on the Mac." : "Nobody is invited yet. Send someone an invite link with the person button on this chat's tab; they read this chat's projects and chat here.";
}
