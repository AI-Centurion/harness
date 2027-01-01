package main

import (
	"encoding/json"

	"go.mau.fi/whatsmeow/proto/waE2E"
	"go.mau.fi/whatsmeow/types"
	"google.golang.org/protobuf/proto"
)

type content struct {
	kind, text, fileName, mime string
	media                      []byte
}

// contentOf reads what a message shows; nil for one that shows nothing of its own, such as a reaction.
func contentOf(m *waE2E.Message) *content {
	media := func(kind, text, fileName, mime string, only *waE2E.Message) *content {
		// A message that cannot be packed shows without its media.
		packed, _ := proto.Marshal(only)
		return &content{kind: kind, text: text, fileName: fileName, mime: mime, media: packed}
	}
	switch {
	case m.GetConversation() != "":
		return &content{kind: "text", text: m.GetConversation()}
	case m.GetExtendedTextMessage() != nil:
		return &content{kind: "text", text: m.GetExtendedTextMessage().GetText()}
	case m.GetImageMessage() != nil:
		i := m.GetImageMessage()
		return media("image", i.GetCaption(), "", i.GetMimetype(), &waE2E.Message{ImageMessage: i})
	case m.GetVideoMessage() != nil:
		v := m.GetVideoMessage()
		return media("video", v.GetCaption(), "", v.GetMimetype(), &waE2E.Message{VideoMessage: v})
	case m.GetAudioMessage() != nil:
		a := m.GetAudioMessage()
		return media("audio", "", "", a.GetMimetype(), &waE2E.Message{AudioMessage: a})
	case m.GetStickerMessage() != nil:
		s := m.GetStickerMessage()
		return media("sticker", "", "", s.GetMimetype(), &waE2E.Message{StickerMessage: s})
	case m.GetDocumentMessage() != nil:
		d := m.GetDocumentMessage()
		return media("document", d.GetCaption(), d.GetFileName(), d.GetMimetype(), &waE2E.Message{DocumentMessage: d})
	case m.GetLocationMessage() != nil:
		return &content{kind: "other", text: "Location: " + m.GetLocationMessage().GetName() + " " + m.GetLocationMessage().GetAddress()}
	case m.GetContactMessage() != nil:
		return &content{kind: "other", text: "Contact: " + m.GetContactMessage().GetDisplayName()}
	case m.GetPollCreationMessage() != nil:
		return &content{kind: "other", text: "Poll: " + m.GetPollCreationMessage().GetName()}
	case m.GetPollCreationMessageV3() != nil:
		return &content{kind: "other", text: "Poll: " + m.GetPollCreationMessageV3().GetName()}
	}
	return nil
}

func editOf(change *waE2E.ProtocolMessage, chat, sender string, fromMe bool) []edit {
	e := edit{Conversation: chat, ID: change.GetKey().GetID(), Sender: sender, FromMe: fromMe}
	switch change.GetType() {
	case waE2E.ProtocolMessage_REVOKE:
		e.Deleted = true
	case waE2E.ProtocolMessage_MESSAGE_EDIT:
		content := contentOf(change.GetEditedMessage())
		if content == nil {
			return nil
		}
		e.Text = content.text
	default:
		return nil
	}
	return []edit{e}
}

// serviceData holds the addresses exactly as WhatsApp gave them, and the message's media part.
type serviceData struct {
	Chat   types.JID `json:"chat"`
	Sender types.JID `json:"sender"`
	Media  []byte    `json:"media,omitempty"`
}

func writeServiceData(d serviceData) string {
	b, _ := json.Marshal(d)
	return string(b)
}

func readServiceData(s string) (d serviceData, err error) {
	err = json.Unmarshal([]byte(s), &d)
	return
}
