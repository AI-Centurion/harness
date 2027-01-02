package main

import (
	"cmp"

	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

// messageFrom is the message in a room's event, if it holds one. SentAt comes from milliseconds.
func messageFrom(room id.RoomID, eventID id.EventID, sender id.UserID, kind event.Type, content *event.Content, sentAt int64) (message, bool) {
	c, ok := content.Parsed.(*event.MessageEventContent)
	if !ok || (kind != event.EventMessage && kind != event.EventSticker) || sender == bridgeAddress {
		return message{}, false
	}
	m := message{Conversation: string(room), ID: string(eventID), Sender: string(sender), FromMe: sender == userAddress, Kind: "text", Text: c.Body, SentAt: sentAt / 1000}
	kinds := map[event.MessageType]string{event.MsgImage: "image", event.MsgVideo: "video", event.MsgAudio: "audio", event.MsgFile: "document"}
	m.Kind = cmp.Or(kinds[c.MsgType], "text")
	if kind == event.EventSticker {
		m.Kind = "sticker"
	}
	if m.Kind != "text" {
		// The body is the caption when there is one, and the file's name otherwise.
		m.FileName = cmp.Or(c.FileName, c.Body)
		if c.FileName == "" || c.FileName == c.Body {
			m.Text = ""
		}
		m.Mime = c.GetInfo().MimeType
		m.ServiceData = string(c.URL)
	}
	return m, true
}

// withNewContent is the edit of a message to c. A photo first comes as a text, and as an edit once the phone has it.
func withNewContent(change edit, kind event.Type, c *event.MessageEventContent) edit {
	m, ok := messageFrom(id.RoomID(change.Conversation), id.EventID(change.ID), id.UserID(change.Sender), kind, &event.Content{Parsed: c}, 0)
	if !ok || m.Kind == "text" {
		change.Text = c.Body
		return change
	}
	change.Text = m.Text
	change.Media = &media{Kind: m.Kind, FileName: m.FileName, Mime: m.Mime, ServiceData: m.ServiceData}
	return change
}
