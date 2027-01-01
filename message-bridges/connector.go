package main

import (
	"context"
	"crypto/rand"
	"crypto/sha256"
	"encoding/base64"
	"errors"
	"fmt"
	"os"
	"strings"
	"sync"
	"sync/atomic"

	"maunium.net/go/mautrix"
	"maunium.net/go/mautrix/bridgev2"
	"maunium.net/go/mautrix/bridgev2/database"
	"maunium.net/go/mautrix/bridgev2/networkid"
	"maunium.net/go/mautrix/bridgev2/status"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

// The bridge names everyone by a Matrix address. These exist only inside this program and as addresses in Harness.
const (
	serverName     = "harness.invalid"
	userAddress    = id.UserID("@user:" + serverName)
	bridgeAddress  = id.UserID("@bridge:" + serverName)
	contactAddress = "@contact_"
)

var errNotKept = errors.New("Harness does not keep this")

type sentText struct {
	room id.RoomID
	text string
}

// harnessConnector stands where the bridge expects a Matrix server: rooms are conversations, and what is sent to a room
// goes to Harness.
type harnessConnector struct {
	bridge *bridgev2.Bridge
	// The folder media is saved in.
	media string
	// The user is unlinking, so a lost session is no failure.
	unlinking atomic.Bool

	sending sync.Mutex
	// The texts being sent, by event, with who waits for the result.
	waiting map[id.EventID]chan error
	sent    map[id.EventID]sentText
}

var _ bridgev2.MatrixConnector = (*harnessConnector)(nil)

func newConnector(media string) *harnessConnector {
	return &harnessConnector{media: media, waiting: map[id.EventID]chan error{}, sent: map[id.EventID]sentText{}}
}

func (h *harnessConnector) Init(bridge *bridgev2.Bridge)  { h.bridge = bridge }
func (h *harnessConnector) Start(context.Context) error   { return nil }
func (h *harnessConnector) PreStop()                      {}
func (h *harnessConnector) Stop()                         {}
func (h *harnessConnector) ServerName() string            { return serverName }
func (h *harnessConnector) BotIntent() bridgev2.MatrixAPI { return &account{h, bridgeAddress} }

func (h *harnessConnector) GetCapabilities() *bridgev2.MatrixCapabilities {
	return &bridgev2.MatrixCapabilities{AutoJoinInvites: true, BatchSending: true}
}

func (h *harnessConnector) FormatGhostMXID(contact networkid.UserID) id.UserID {
	return id.UserID(contactAddress + base64.RawURLEncoding.EncodeToString([]byte(contact)) + ":" + serverName)
}

func (h *harnessConnector) ParseGhostMXID(address id.UserID) (networkid.UserID, bool) {
	encoded, isContact := strings.CutPrefix(strings.TrimSuffix(string(address), ":"+serverName), contactAddress)
	contact, err := base64.RawURLEncoding.DecodeString(encoded)
	return networkid.UserID(contact), isContact && err == nil
}

func (h *harnessConnector) GhostIntent(contact networkid.UserID) bridgev2.MatrixAPI {
	return &account{h, h.FormatGhostMXID(contact)}
}

// NewUserIntent makes the bridge send the user's own messages as the user.
func (h *harnessConnector) NewUserIntent(_ context.Context, address id.UserID, _ string) (bridgev2.MatrixAPI, string, error) {
	return &account{h, address}, "", nil
}

func (h *harnessConnector) SendBridgeStatus(_ context.Context, s *status.BridgeState) error {
	if h.unlinking.Load() {
		return nil
	}
	// An account whose session ended must be linked again, which starts this program afresh.
	if s.StateEvent == status.StateBadCredentials || s.StateEvent == status.StateLoggedOut {
		stop(stateMessage(s))
	}
	states := map[status.BridgeStateEvent]string{
		status.StateConnecting:          "connecting",
		status.StateBackfilling:         "connected",
		status.StateConnected:           "connected",
		status.StateTransientDisconnect: "disconnected",
		status.StateUnknownError:        "disconnected",
	}
	if state := states[s.StateEvent]; state != "" {
		e := harnessEvent{Type: "state", State: state, Account: s.RemoteName}
		if state == "disconnected" {
			e.Error = stateMessage(s)
		}
		emitFromBridge(e)
	}
	return nil
}

func stateMessage(s *status.BridgeState) string {
	if s.Message != "" {
		return s.Message
	}
	return fmt.Sprintf("The phone's link ended (%s).", s.Error)
}

// awaitStatus gives the result of sending the text in event.
func (h *harnessConnector) awaitStatus(event id.EventID, text sentText) <-chan error {
	result := make(chan error, 1)
	h.sending.Lock()
	defer h.sending.Unlock()
	h.waiting[event] = result
	h.sent[event] = text
	return result
}

func (h *harnessConnector) SendMessageStatus(_ context.Context, s *bridgev2.MessageStatus, about *bridgev2.MessageStatusEventInfo) {
	var failure error
	switch s.Status {
	case event.MessageStatusSuccess:
	case event.MessageStatusFail, event.MessageStatusRetriable:
		failure = errors.New("The phone could not send this.")
		if s.Message != "" {
			failure = errors.New(s.Message)
		} else if s.InternalError != nil {
			failure = s.InternalError
		}
		fmt.Fprintln(os.Stderr, "message not sent:", failure)
	default:
		return
	}
	h.sending.Lock()
	defer h.sending.Unlock()
	if result, ok := h.waiting[about.SourceEventID]; ok {
		delete(h.waiting, about.SourceEventID)
		result <- failure
		if failure != nil {
			delete(h.sent, about.SourceEventID)
		}
		return
	}
	// The phone took the text and failed later.
	if text, ok := h.sent[about.SourceEventID]; ok && failure != nil {
		delete(h.sent, about.SourceEventID)
		emitFromBridge(harnessEvent{Type: "update", Edits: []edit{{
			Conversation: string(text.room), ID: string(about.SourceEventID), Sender: string(userAddress), FromMe: true,
			Text: text.text + "\n\nNot sent: " + failure.Error(),
		}}})
	}
}

func (h *harnessConnector) GenerateContentURI(context.Context, networkid.MediaID) (id.ContentURIString, error) {
	return "", errNotKept
}

func (h *harnessConnector) ParseContentURI(context.Context, id.ContentURIString) (networkid.MediaID, error) {
	return nil, errNotKept
}

func (h *harnessConnector) GetPowerLevels(context.Context, id.RoomID) (*event.PowerLevelsEventContent, error) {
	return &event.PowerLevelsEventContent{Users: map[id.UserID]int{bridgeAddress: 9001}}, nil
}

func (h *harnessConnector) GetMembers(context.Context, id.RoomID) (map[id.UserID]*event.MemberEventContent, error) {
	return map[id.UserID]*event.MemberEventContent{}, nil
}

func (h *harnessConnector) GetMemberInfo(context.Context, id.RoomID, id.UserID) (*event.MemberEventContent, error) {
	return &event.MemberEventContent{Membership: event.MembershipJoin}, nil
}

// BatchSend takes older messages: those from before the account was linked, or those missed while Harness was closed.
func (h *harnessConnector) BatchSend(_ context.Context, room id.RoomID, batch *mautrix.ReqBeeperBatchSend, _ []*bridgev2.MatrixSendExtra) (*mautrix.RespBeeperBatchSend, error) {
	ids := make([]id.EventID, len(batch.Events))
	update := harnessEvent{Type: "update", History: !batch.Forward}
	for i, e := range batch.Events {
		ids[i] = e.ID
		if m, ok := messageFrom(room, e.ID, e.Sender, e.Type, &e.Content, e.Timestamp); ok {
			m.Read = m.FromMe || batch.MarkReadBy == userAddress
			update.Messages = append(update.Messages, m)
		}
	}
	emitFromBridge(update)
	return &mautrix.RespBeeperBatchSend{EventIDs: ids}, nil
}

func (h *harnessConnector) GenerateDeterministicRoomID(key networkid.PortalKey) id.RoomID {
	return id.RoomID("!" + hashed(string(key.ID), string(key.Receiver)) + ":" + serverName)
}

func (h *harnessConnector) GenerateDeterministicEventID(room id.RoomID, _ networkid.PortalKey, message networkid.MessageID, part networkid.PartID) id.EventID {
	return id.EventID("$" + hashed(string(room), string(message), string(part)))
}

func (h *harnessConnector) GenerateReactionEventID(room id.RoomID, target *database.Message, sender networkid.UserID, emoji networkid.EmojiID) id.EventID {
	return id.EventID("$" + hashed(string(room), string(target.ID), string(sender), string(emoji)))
}

func hashed(parts ...string) string {
	sum := sha256.Sum256([]byte(strings.Join(parts, "\x00")))
	return base64.RawURLEncoding.EncodeToString(sum[:])
}

func randomEventID() id.EventID { return id.EventID("$" + rand.Text()) }
