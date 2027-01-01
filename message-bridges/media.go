package main

import (
	"bytes"
	"context"
	"io"
	"os"
	"path/filepath"
	"strings"

	"maunium.net/go/mautrix/bridgev2"
	"maunium.net/go/mautrix/event"
	"maunium.net/go/mautrix/id"
)

// Media is kept as files named at random, whose addresses are this and the name.
const mediaAddress = "mxc://" + serverName + "/"

func (h *harnessConnector) mediaFile(address id.ContentURIString) (string, error) {
	name, ok := strings.CutPrefix(string(address), mediaAddress)
	if !ok || name != filepath.Base(name) {
		return "", os.ErrNotExist
	}
	file := filepath.Join(h.media, name)
	_, err := os.Stat(file)
	return file, err
}

func (a *account) UploadMedia(ctx context.Context, room id.RoomID, data []byte, fileName, mime string) (id.ContentURIString, *event.EncryptedFileInfo, error) {
	return a.UploadMediaStream(ctx, room, int64(len(data)), false, func(file io.Writer) (*bridgev2.FileStreamResult, error) {
		_, err := io.Copy(file, bytes.NewReader(data))
		return &bridgev2.FileStreamResult{FileName: fileName, MimeType: mime}, err
	})
}

func (a *account) UploadMediaStream(_ context.Context, _ id.RoomID, _ int64, _ bool, write bridgev2.FileStreamCallback) (id.ContentURIString, *event.EncryptedFileInfo, error) {
	file, err := os.CreateTemp(a.h.media, "")
	if err != nil {
		return "", nil, err
	}
	defer file.Close()
	result, err := write(file)
	if err != nil {
		_ = os.Remove(file.Name())
		return "", nil, err
	}
	if result.ReplacementFile != "" {
		if err := os.Rename(result.ReplacementFile, file.Name()); err != nil {
			return "", nil, err
		}
	}
	return id.ContentURIString(mediaAddress + filepath.Base(file.Name())), nil, nil
}

func (a *account) DownloadMedia(_ context.Context, address id.ContentURIString, _ *event.EncryptedFileInfo) ([]byte, error) {
	file, err := a.h.mediaFile(address)
	if err != nil {
		return nil, err
	}
	return os.ReadFile(file)
}

func (a *account) DownloadMediaToFile(_ context.Context, address id.ContentURIString, _ *event.EncryptedFileInfo, _ bool, use func(*os.File) error) error {
	path, err := a.h.mediaFile(address)
	if err != nil {
		return err
	}
	file, err := os.Open(path)
	if err != nil {
		return err
	}
	defer file.Close()
	return use(file)
}
