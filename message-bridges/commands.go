package main

import (
	"context"
	"errors"
	"fmt"
	"os"
	"time"

	"maunium.net/go/mautrix/bridgev2"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

func (p *program) answer(c command) {
	answer := harnessEvent{Type: "answer", Request: c.Request}
	var err error
	switch c.Type {
	case "sign_in":
		answer.Script, err = p.startSignIn(c.Method, c.Cookies)
	case "sign_in_check":
		answer.Script, err = p.submitSignIn(map[string]string{"botguard_token": c.Result})
	case "send":
		err = p.send(id.RoomID(c.Conversation), c.Text)
	case "read":
		err = p.markRead(id.RoomID(c.Conversation), c.Messages)
	case "download":
		answer.File, err = p.connector.mediaFile(id.ContentURIString(c.ServiceData))
	case "unlink":
		err = p.unlink()
	default:
		err = fmt.Errorf("unknown command %q", c.Type)
	}
	if err != nil {
		answer.Error = readable(err)
	}
	emit(answer)
	if c.Type == "unlink" && err == nil {
		os.Exit(0)
	}
}

// readable is the part of err meant for people.
func readable(err error) string {
	var response bridgev2.RespError
	if errors.As(err, &response) && response.Err != "" {
		return response.Err
	}
	var human bridgev2.HumanError
	if errors.As(err, &human) {
		return human.HumanError()
	}
	return err.Error()
}

func (p *program) context() context.Context { return p.bridge.Log.WithContext(p.bridge.BackgroundCtx) }

// send waits for the phone to take the text. Once 30 seconds pass without an answer it counts as sent; a failure after
// that marks the message.
func (p *program) send(room id.RoomID, text string) error {
	eventID := randomEventID()
	result := p.connector.awaitStatus(eventID, sentText{room, text})
	now := time.Now()
	p.bridge.QueueMatrixEvent(p.context(), &event.Event{
		ID: eventID, RoomID: room, Sender: userAddress, Type: event.EventMessage, Timestamp: now.UnixMilli(),
		Content: event.Content{Parsed: &event.MessageEventContent{MsgType: event.MsgText, Body: text}},
	})
	select {
	case err := <-result:
		if err != nil {
			return err
		}
	case <-time.After(30 * time.Second):
	}
	emitFromBridge(harnessEvent{Type: "update", Messages: []message{{
		Conversation: string(room), ID: string(eventID), Sender: string(userAddress), FromMe: true, Read: true, Kind: "text", Text: text, SentAt: now.Unix(),
	}}})
	return nil
}

func (p *program) markRead(room id.RoomID, messages []readMessage) error {
	if len(messages) == 0 {
		return nil
	}
	content := event.ReceiptEventContent{}
	content.Set(id.EventID(messages[len(messages)-1].ID), event.ReceiptTypeRead, userAddress, event.ReadReceipt{Timestamp: time.Now()})
	p.bridge.QueueMatrixEvent(p.context(), &event.Event{RoomID: room, Type: event.EphemeralEventReceipt, Content: event.Content{Parsed: &content}})
	return nil
}

func (p *program) unlink() error {
	user, err := p.bridge.GetUserByMXID(p.context(), userAddress)
	if err != nil {
		return err
	}
	p.connector.unlinking.Store(true)
	for _, login := range user.GetUserLogins() {
		login.Logout(p.context())
	}
	return removeSession(p.folder)
}
