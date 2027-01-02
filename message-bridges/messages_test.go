package main

import (
	"testing"

	"maunium.net/go/mautrix/event"
)

func TestAPhotoReplacesTheTextThatStoodForIt(t *testing.T) {
	change := edit{Conversation: "!room", ID: "$one", Sender: "@maria"}
	photo := &event.MessageEventContent{MsgType: event.MsgImage, Body: "IMG_0135.heic", URL: "mxc://harness/1", Info: &event.FileInfo{MimeType: "image/heic"}}
	got := withNewContent(change, event.EventMessage, photo)
	want := media{Kind: "image", FileName: "IMG_0135.heic", Mime: "image/heic", ServiceData: "mxc://harness/1"}
	if got.ID != "$one" || got.Text != "" || got.Media == nil || *got.Media != want {
		t.Fatalf("got %+v with media %+v", got, got.Media)
	}
}

func TestAnEditedTextStaysAText(t *testing.T) {
	got := withNewContent(edit{ID: "$one", Sender: "@maria"}, event.EventMessage, &event.MessageEventContent{MsgType: event.MsgText, Body: "changed"})
	if got.Text != "changed" || got.Media != nil {
		t.Fatalf("got %+v", got)
	}
}
