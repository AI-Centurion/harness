package main

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"os"
	"path/filepath"
	"time"

	"go.mau.fi/whatsmeow"
	"go.mau.fi/whatsmeow/proto/waE2E"
	"go.mau.fi/whatsmeow/types"
	"google.golang.org/protobuf/proto"
)

func (h *helper) answer(c command) {
	answer := event{Type: "answer", Request: c.Request}
	ctx, cancel := context.WithTimeout(context.Background(), 90*time.Second)
	defer cancel()
	var err error
	switch c.Type {
	case "send":
		err = h.send(ctx, c)
	case "read":
		err = h.markRead(ctx, c)
	case "download":
		answer.File, err = h.download(ctx, c)
	case "unlink":
		err = h.client.Logout(ctx)
	default:
		err = fmt.Errorf("unknown command %q", c.Type)
	}
	if err != nil {
		answer.Error = err.Error()
	}
	emit(answer)
	if c.Type == "unlink" && err == nil {
		stop("")
	}
}

func (h *helper) send(ctx context.Context, c command) error {
	to, err := types.ParseJID(c.Conversation)
	if err != nil {
		return err
	}
	sent, err := h.client.SendMessage(ctx, to, &waE2E.Message{Conversation: proto.String(c.Text)})
	if err != nil {
		return err
	}
	emit(event{Type: "update", Messages: []message{{
		Conversation: c.Conversation, ID: sent.ID, Sender: h.ownAddress(), FromMe: true, Read: true,
		Kind: "text", Text: c.Text, SentAt: sent.Timestamp.Unix(),
	}}})
	return nil
}

// markRead also shows the senders that their messages were read, as WhatsApp's own apps do.
func (h *helper) markRead(ctx context.Context, c command) error {
	type from struct{ chat, sender types.JID }
	ids := map[from][]types.MessageID{}
	for _, m := range c.Messages {
		data, err := readServiceData(m.ServiceData)
		if err != nil {
			return err
		}
		key := from{data.Chat, data.Sender}
		ids[key] = append(ids[key], m.ID)
	}
	for f, messages := range ids {
		if err := h.client.MarkRead(ctx, messages, time.Now(), f.chat, f.sender); err != nil {
			return err
		}
	}
	return nil
}

// download gives the path of the message's media, fetched from WhatsApp the first time.
func (h *helper) download(ctx context.Context, c command) (string, error) {
	// The ID comes from the sender, so it is not used as a file name.
	hash := sha256.Sum256([]byte(c.Conversation + "\n" + c.MessageID))
	file := filepath.Join(h.folder, "media", hex.EncodeToString(hash[:]))
	if _, err := os.Stat(file); err == nil {
		return file, nil
	}
	data, err := readServiceData(c.ServiceData)
	if err != nil {
		return "", err
	}
	var media waE2E.Message
	if err := proto.Unmarshal(data.Media, &media); err != nil {
		return "", err
	}
	bytes, err := h.client.DownloadAny(ctx, &media)
	if errors.Is(err, whatsmeow.ErrMediaDownloadFailedWith403) || errors.Is(err, whatsmeow.ErrMediaDownloadFailedWith404) || errors.Is(err, whatsmeow.ErrMediaDownloadFailedWith410) {
		return "", errors.New("WhatsApp no longer has this file.")
	}
	if err != nil {
		return "", err
	}
	if err := os.WriteFile(file+".part", bytes, 0o600); err != nil {
		return "", err
	}
	return file, os.Rename(file+".part", file)
}
