package main

import (
	"context"

	"go.mau.fi/whatsmeow/types"
	"go.mau.fi/whatsmeow/types/events"
)

func (h *helper) onEvent(raw any) {
	ctx := context.Background()
	switch e := raw.(type) {
	case *events.PairSuccess:
		emit(event{Type: "linked"})
	case *events.Connected:
		emit(event{Type: "state", State: "connected", Account: placeholderName(h.client.Store.ID.ToNonAD())})
		go h.emitNames(ctx)
	case *events.Disconnected:
		emitState("disconnected", "")
	case *events.LoggedOut:
		stop("The phone removed this link: " + e.Reason.String())
	case *events.TemporaryBan:
		emitState("disconnected", e.String())
	case *events.ClientOutdated:
		emitState("disconnected", "WhatsApp no longer accepts this version of the WhatsApp library. Harness needs an update.")
	case *events.StreamReplaced:
		emitState("disconnected", "Another copy of Harness is using this link.")
	case *events.AppStateSyncComplete:
		go h.emitNames(ctx)
	case *events.Contact:
		h.emitPerson(ctx, e.JID, "")
	case *events.JoinedGroup:
		emit(event{Type: "update", Conversations: []conversation{{Address: e.JID.String(), Name: e.GroupInfo.Name, Group: true}}})
	case *events.GroupInfo:
		if e.Name != nil {
			emit(event{Type: "update", Conversations: []conversation{{Address: e.JID.String(), Name: e.Name.Name, Group: true}}})
		}
	case *events.Message:
		u := event{Type: "update"}
		h.add(ctx, &u, e, false)
		emitUpdate(u)
	case *events.HistorySync:
		h.onHistory(ctx, e)
	case *events.Receipt:
		if e.Type == types.ReceiptTypeReadSelf || (e.Type == types.ReceiptTypeRead && e.IsFromMe) {
			emit(event{Type: "update", ReadUpTo: []readUpTo{{Conversation: h.address(ctx, e.Chat).String(), At: e.Timestamp.Unix()}}})
		}
	}
}

func emitUpdate(u event) {
	if len(u.Messages)+len(u.Edits)+len(u.People)+len(u.Conversations) > 0 {
		emit(u)
	}
}

// onHistory passes on the older chats the phone sends after linking, one update per chat.
func (h *helper) onHistory(ctx context.Context, e *events.HistorySync) {
	for _, chat := range e.Data.GetConversations() {
		jid, err := types.ParseJID(chat.GetID())
		if err != nil {
			continue
		}
		u := event{Type: "update", History: true}
		unread := int(chat.GetUnreadCount())
		// Newest first.
		for _, m := range chat.GetMessages() {
			parsed, err := h.client.ParseWebMessage(jid, m.GetMessage())
			if err != nil {
				continue
			}
			read := unread <= 0
			if !parsed.Info.IsFromMe {
				unread--
			}
			h.add(ctx, &u, parsed, read)
		}
		if name := chat.GetName(); name != "" && jid.Server == types.GroupServer {
			u.Conversations = append(u.Conversations, conversation{Address: jid.String(), Name: name, Group: true})
		}
		emitUpdate(u)
	}
}

// add puts one message, and the names of its chat and sender, in the update.
func (h *helper) add(ctx context.Context, u *event, e *events.Message, read bool) {
	info := e.Info
	if info.Chat.Server != types.DefaultUserServer && info.Chat.Server != types.HiddenUserServer && info.Chat.Server != types.GroupServer {
		return // Status updates, broadcasts and channels.
	}
	chat, sender := h.address(ctx, info.Chat), h.address(ctx, info.Sender)
	if change := e.Message.GetProtocolMessage(); change != nil {
		u.Edits = append(u.Edits, editOf(change, chat.String(), sender.String(), info.IsFromMe)...)
		return
	}
	content := contentOf(e.Message)
	if content == nil {
		return
	}
	if e.IsEdit {
		u.Edits = append(u.Edits, edit{Conversation: chat.String(), ID: info.ID, Sender: sender.String(), FromMe: info.IsFromMe, Text: content.text})
		return
	}
	m := message{
		Conversation: chat.String(), ID: info.ID, Sender: sender.String(), FromMe: info.IsFromMe, Read: read || info.IsFromMe,
		Kind: content.kind, Text: content.text, FileName: content.fileName, Mime: content.mime, SentAt: info.Timestamp.Unix(),
		ServiceData: writeServiceData(serviceData{Chat: info.Chat, Sender: info.Sender, Media: content.media}),
	}
	u.Conversations = append(u.Conversations, conversation{Address: chat.String(), Group: info.IsGroup})
	if !info.IsGroup {
		name := ""
		if !info.IsFromMe {
			name = info.PushName
		}
		u.People = append(u.People, h.person(ctx, chat, name))
	}
	if info.IsGroup && !info.IsFromMe {
		u.People = append(u.People, h.person(ctx, sender, info.PushName))
	}
	u.Messages = append(u.Messages, m)
}
