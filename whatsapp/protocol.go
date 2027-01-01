package main

import (
	"encoding/json"
	"os"
	"sync"
)

// command is what Harness sends. Request numbers the answer.
type command struct {
	Request int64 `json:"request"`
	// send, read, download or unlink.
	Type         string        `json:"type"`
	Conversation string        `json:"conversation"`
	Text         string        `json:"text"`
	Messages     []readMessage `json:"messages"`
	ServiceData  string        `json:"service_data"`
	MessageID    string        `json:"message_id"`
}

type readMessage struct {
	ID          string `json:"id"`
	ServiceData string `json:"service_data"`
}

// event is what the helper sends. Type: state, linked, update or answer.
type event struct {
	Type          string         `json:"type"`
	State         string         `json:"state,omitempty"`
	Code          string         `json:"code,omitempty"`
	Account       string         `json:"account,omitempty"`
	Error         string         `json:"error,omitempty"`
	Request       int64          `json:"request,omitempty"`
	File          string         `json:"file,omitempty"`
	People        []person       `json:"people,omitempty"`
	Conversations []conversation `json:"conversations,omitempty"`
	Messages      []message      `json:"messages,omitempty"`
	// Whether the messages are older ones the phone sent after linking.
	History  bool       `json:"history,omitempty"`
	Edits    []edit     `json:"edits,omitempty"`
	ReadUpTo []readUpTo `json:"read_up_to,omitempty"`
}

// person names an address. Placeholder: a phone number, used only until a name is known.
type person struct {
	Address     string `json:"address"`
	Name        string `json:"name"`
	Placeholder bool   `json:"placeholder"`
}

type conversation struct {
	Address string `json:"address"`
	Name    string `json:"name"`
	Group   bool   `json:"group"`
}

type message struct {
	Conversation string `json:"conversation"`
	ID           string `json:"id"`
	Sender       string `json:"sender"`
	FromMe       bool   `json:"from_me"`
	Read         bool   `json:"read"`
	// text, image, video, audio, document, sticker or other.
	Kind     string `json:"kind"`
	Text     string `json:"text"`
	FileName string `json:"file_name"`
	Mime     string `json:"mime"`
	// Seconds since 1970.
	SentAt int64 `json:"sent_at"`
	// What this helper needs to mark the message read or download its media; Harness gives it back unread.
	ServiceData string `json:"service_data"`
}

type edit struct {
	Conversation string `json:"conversation"`
	ID           string `json:"id"`
	Sender       string `json:"sender"`
	FromMe       bool   `json:"from_me"`
	Text         string `json:"text"`
	Deleted      bool   `json:"deleted"`
}

// readUpTo: the user read the conversation on another device, up to this time.
type readUpTo struct {
	Conversation string `json:"conversation"`
	At           int64  `json:"at"`
}

var writing sync.Mutex
var output = json.NewEncoder(os.Stdout)

func emit(e event) {
	writing.Lock()
	defer writing.Unlock()
	_ = output.Encode(e)
}

func emitState(state, err string) { emit(event{Type: "state", State: state, Error: err}) }
