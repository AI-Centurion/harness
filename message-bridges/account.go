package main

import (
	"context"
	"strings"
	"time"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/bridgev2"
	"maunium.net/go/mautrix/bridgev2/database"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

// account is who the bridge acts as: a contact, the user, or the bridge itself.
type account struct {
	h       *harnessConnector
	address id.UserID
}

var _ bridgev2.MatrixAPI = (*account)(nil)

func (a *account) GetMXID() id.UserID   { return a.address }
func (a *account) IsDoublePuppet() bool { return a.address == userAddress }

func (a *account) SendMessage(ctx context.Context, room id.RoomID, kind event.Type, content *event.Content, extra *bridgev2.MatrixSendExtra) (*mautrix.RespSendEvent, error) {
	eventID, sentAt := randomEventID(), time.Now()
	if extra != nil {
		if extra.MessageMeta != nil {
			eventID = a.h.GenerateDeterministicEventID(room, extra.MessageMeta.Room, extra.MessageMeta.ID, extra.MessageMeta.PartID)
		}
		if !extra.Timestamp.IsZero() {
			sentAt = extra.Timestamp
		}
	}
	response := &mautrix.RespSendEvent{EventID: eventID}
	change := edit{Conversation: string(room), Sender: string(a.address), FromMe: a.IsDoublePuppet()}
	switch c := content.Parsed.(type) {
	case *event.RedactionEventContent:
		change.ID, change.Deleted = string(c.Redacts), true
		emitFromBridge(harnessEvent{Type: "update", Edits: []edit{change}})
	case *event.MessageEventContent:
		if c.NewContent != nil && c.RelatesTo.GetReplaceID() != "" {
			change.ID = string(c.RelatesTo.GetReplaceID())
			emitFromBridge(harnessEvent{Type: "update", Edits: []edit{withNewContent(change, kind, c.NewContent)}})
		} else if m, ok := messageFrom(room, eventID, a.address, kind, content, sentAt.UnixMilli()); ok {
			m.Read = m.FromMe
			emitFromBridge(harnessEvent{Type: "update", Messages: []message{m}})
		}
	}
	return response, nil
}

func (a *account) SendState(ctx context.Context, room id.RoomID, _ event.Type, _ string, content *event.Content, _ time.Time) (*mautrix.RespSendEvent, error) {
	if c, ok := content.Parsed.(*event.RoomNameEventContent); ok {
		portal, err := a.h.bridge.GetPortalByMXID(ctx, room)
		if err != nil {
			return nil, err
		}
		if portal != nil {
			a.h.emitConversation(room, c.Name, portal.RoomType == database.RoomTypeDM)
		}
	}
	return &mautrix.RespSendEvent{EventID: randomEventID()}, nil
}

func (h *harnessConnector) emitConversation(room id.RoomID, name string, direct bool) {
	emitFromBridge(harnessEvent{Type: "update", Conversations: []conversation{{Address: string(room), Name: name, Group: !direct}}})
}

func (a *account) CreateRoom(_ context.Context, room *mautrix.ReqCreateRoom) (id.RoomID, error) {
	if room.CreationContent["type"] == event.RoomTypeSpace {
		return room.BeeperLocalRoomID, nil
	}
	name := ""
	for _, state := range room.InitialState {
		if c, ok := state.Content.Parsed.(*event.RoomNameEventContent); ok {
			name = c.Name
		}
	}
	a.h.emitConversation(room.BeeperLocalRoomID, name, room.IsDirect)
	return room.BeeperLocalRoomID, nil
}

func (a *account) SetDisplayName(_ context.Context, name string) error {
	emitFromBridge(harnessEvent{Type: "update", People: []person{{Address: string(a.address), Name: name}}})
	return nil
}

// SetExtraProfileMeta tells a contact's phone number, among what the bridge knows of them.
func (a *account) SetExtraProfileMeta(_ context.Context, data any) error {
	profile, ok := data.(*event.BeeperProfileExtra)
	if !ok {
		return nil
	}
	for _, identifier := range profile.Identifiers {
		if number, isNumber := strings.CutPrefix(identifier, "tel:"); isNumber {
			emitFromBridge(harnessEvent{Type: "update", PhoneNumbers: []phoneNumber{{Address: string(a.address), Number: number}}})
		}
	}
	return nil
}

// MarkRead is the user reading the conversation on the phone; contacts reading the user's messages is not shown.
func (a *account) MarkRead(_ context.Context, room id.RoomID, _ id.EventID, at time.Time) error {
	if a.address == userAddress {
		emitFromBridge(harnessEvent{Type: "update", ReadUpTo: []readUpTo{{Conversation: string(room), At: at.Unix()}}})
	}
	return nil
}

// The rest has no place in Harness yet.

func (a *account) MarkUnread(context.Context, id.RoomID, bool) error { return nil }
func (a *account) MarkTyping(context.Context, id.RoomID, bridgev2.TypingType, time.Duration) error {
	return nil
}
func (a *account) SetAvatarURL(context.Context, id.ContentURIString) error   { return nil }
func (a *account) SetProfile(context.Context, any) error                     { return nil }
func (a *account) DeleteRoom(context.Context, id.RoomID, bool) error         { return nil }
func (a *account) EnsureInvited(context.Context, id.RoomID, id.UserID) error { return nil }
func (a *account) EnsureJoined(context.Context, id.RoomID, ...bridgev2.EnsureJoinedParams) error {
	return nil
}
func (a *account) TagRoom(context.Context, id.RoomID, event.RoomTag, bool) error { return nil }
func (a *account) MuteRoom(context.Context, id.RoomID, time.Time) error          { return nil }
func (a *account) GetEvent(context.Context, id.RoomID, id.EventID) (*event.Event, error) {
	return nil, errNotKept
}
