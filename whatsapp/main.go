// harness-whatsapp links one WhatsApp account and passes its messages to Harness.
// It reads one JSON command per line on stdin and writes one JSON event per line on stdout. It ends when stdin closes.
//
//	harness-whatsapp <folder for the session and downloaded media>
package main

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"time"

	_ "github.com/mattn/go-sqlite3"
	"github.com/rs/zerolog"
	"go.mau.fi/whatsmeow"
	"go.mau.fi/whatsmeow/store"
	"go.mau.fi/whatsmeow/store/sqlstore"
	waLog "go.mau.fi/whatsmeow/util/log"
	"google.golang.org/protobuf/proto"
)

type helper struct {
	client *whatsmeow.Client
	folder string
}

func main() {
	if len(os.Args) != 2 {
		fmt.Fprintln(os.Stderr, "usage: harness-whatsapp <folder>")
		os.Exit(2)
	}
	if err := run(os.Args[1]); err != nil {
		emitState("unlinked", err.Error())
		os.Exit(1)
	}
}

func run(folder string) error {
	ctx := context.Background()
	if err := os.MkdirAll(filepath.Join(folder, "media"), 0o700); err != nil {
		return err
	}
	// stdout carries the events, so the log goes to stderr.
	log := waLog.Zerolog(zerolog.New(os.Stderr).Level(zerolog.WarnLevel))
	sessions, err := sqlstore.New(ctx, "sqlite3", "file:"+filepath.Join(folder, "session.db")+"?_foreign_keys=on&_busy_timeout=5000", log)
	if err != nil {
		return err
	}
	device, err := sessions.GetFirstDevice(ctx)
	if err != nil {
		return err
	}
	// The name the phone shows under Linked devices.
	store.DeviceProps.Os = proto.String("Harness")
	h := &helper{client: whatsmeow.NewClient(device, log), folder: folder}
	h.client.AddEventHandler(h.onEvent)
	if h.client.Store.ID == nil {
		codes, err := h.client.GetQRChannel(ctx)
		if err != nil {
			return err
		}
		go showCodes(codes)
	}
	go h.connect()

	lines := bufio.NewScanner(os.Stdin)
	lines.Buffer(nil, 32<<20)
	for lines.Scan() {
		var c command
		if err := json.Unmarshal(lines.Bytes(), &c); err != nil {
			fmt.Fprintln(os.Stderr, "unreadable command:", err)
			continue
		}
		go h.answer(c)
	}
	h.client.Disconnect()
	return nil
}

// connect keeps trying until the first connection; after that the client reconnects on its own.
func (h *helper) connect() {
	for {
		emitState("connecting", "")
		err := h.client.Connect()
		if err == nil {
			return
		}
		emitState("disconnected", err.Error())
		time.Sleep(5 * time.Second)
	}
}

func showCodes(codes <-chan whatsmeow.QRChannelItem) {
	for item := range codes {
		switch item.Event {
		case whatsmeow.QRChannelEventCode:
			emit(event{Type: "state", State: "linking", Code: item.Code})
		case whatsmeow.QRChannelSuccess.Event:
			emitState("connecting", "")
		case whatsmeow.QRChannelTimeout.Event:
			stop("The code ran out before it was scanned.")
		case whatsmeow.QRChannelEventError:
			stop(fmt.Sprintf("WhatsApp refused the link: %v", item.Error))
		case whatsmeow.QRChannelEventPasskeyRequest, whatsmeow.QRChannelEventPasskeyResponse:
			stop("This account asks for a passkey to link a device, which Harness cannot do yet.")
		default:
			stop("Linking failed: " + item.Event)
		}
	}
}

// stop says why the account is not linked, and ends the helper.
func stop(why string) {
	emitState("unlinked", why)
	os.Exit(0)
}
