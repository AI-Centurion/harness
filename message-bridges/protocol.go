package main

import (
	"encoding/json"
	"os"
	"sync"
)

// command is what Harness sends. Request numbers the answer.
type command struct {
	Request int64 `json:"request"`
	// sign_in, sign_in_check, send, read, download or unlink.
	Type         string        `json:"type"`
	Conversation string        `json:"conversation"`
	Text         string        `json:"text"`
	Messages     []readMessage `json:"messages"`
	ServiceData  string        `json:"service_data"`
	// For sign_in: the account's cookies.
	Cookies map[string]string `json:"cookies"`
	// For sign_in_check: what the script in the answer to sign_in gave.
	Result string `json:"result"`
}

type readMessage struct {
	ID string `json:"id"`
}

// harnessEvent is what this program sends. Type: state, linked, update or answer.
type harnessEvent struct {
	Type  string `json:"type"`
	State string `json:"state,omitempty"`
	// While linking: the emoji to tap on the phone.
	Emoji   string `json:"emoji,omitempty"`
	Account string `json:"account,omitempty"`
	Error   string `json:"error,omitempty"`
	Request int64  `json:"request,omitempty"`
	File    string `json:"file,omitempty"`
	// Google's extra check: a script to run on its page, whose result goes back in sign_in_check.
	Script        string         `json:"script,omitempty"`
	People        []person       `json:"people,omitempty"`
	Conversations []conversation `json:"conversations,omitempty"`
	Messages      []message      `json:"messages,omitempty"`
	// Whether the messages are older ones, read when the account was linked.
	History      bool          `json:"history,omitempty"`
	Edits        []edit        `json:"edits,omitempty"`
	ReadUpTo     []readUpTo    `json:"read_up_to,omitempty"`
	PhoneNumbers []phoneNumber `json:"phone_numbers,omitempty"`
}

// phoneNumber is the number of the person at an address.
type phoneNumber struct {
	Address string `json:"address"`
	Number  string `json:"number"`
}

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
	// The address of the message's media, for download.
	ServiceData string `json:"service_data"`
}

type edit struct {
	Conversation string `json:"conversation"`
	ID           string `json:"id"`
	Sender       string `json:"sender"`
	FromMe       bool   `json:"from_me"`
	Text         string `json:"text"`
	Deleted      bool   `json:"deleted"`
	// What takes the place of what the message held.
	Media *media `json:"media,omitempty"`
}

type media struct {
	Kind        string `json:"kind"`
	FileName    string `json:"file_name"`
	Mime        string `json:"mime"`
	ServiceData string `json:"service_data"`
}

// readUpTo: the user read the conversation on another device, up to this time.
type readUpTo struct {
	Conversation string `json:"conversation"`
	At           int64  `json:"at"`
}

// Harness clears the service's old conversations at the linked event, so what the bridge says before it waits in heldBack.
var (
	writing  sync.Mutex
	output   = json.NewEncoder(os.Stdout)
	linked   bool
	heldBack []harnessEvent
)

func emit(e harnessEvent) {
	writing.Lock()
	defer writing.Unlock()
	_ = output.Encode(e)
}

// emitFromBridge is for what the linked account says.
func emitFromBridge(e harnessEvent) {
	writing.Lock()
	defer writing.Unlock()
	if !linked {
		heldBack = append(heldBack, e)
		return
	}
	_ = output.Encode(e)
}

func emitLinked() {
	writing.Lock()
	defer writing.Unlock()
	linked = true
	_ = output.Encode(harnessEvent{Type: "linked"})
	for _, e := range heldBack {
		_ = output.Encode(e)
	}
	heldBack = nil
}

// stop says why the account is not linked, and ends the program.
func stop(why string) {
	emit(harnessEvent{Type: "state", State: "unlinked", Error: why})
	os.Exit(0)
}
