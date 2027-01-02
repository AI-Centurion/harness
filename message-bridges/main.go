// harness-message-bridges links one messaging account and passes its messages to Harness.
// It reads one JSON command per line on stdin and writes one JSON event per line on stdout. It ends when stdin closes.
//
//	harness-message-bridges <service> <folder for the session and media> [link]
//
// With link, it forgets the last account and waits for a sign_in command.
package main

import (
	"bufio"
	"context"
	"encoding/json"
	"fmt"
	"os"
	"path/filepath"
	"syscall"

	"github.com/rs/zerolog"
	"go.mau.fi/util/dbutil"
	_ "go.mau.fi/util/dbutil/litestream"
	"maunium.net/go/mautrix/bridgev2"
	"maunium.net/go/mautrix/bridgev2/bridgeconfig"
	"maunium.net/go/mautrix/bridgev2/networkid"
	"maunium.net/go/mautrix/id"
)

type program struct {
	bridge    *bridgev2.Bridge
	connector *harnessConnector
	signIn    bridgev2.LoginProcess
	// The bridge's name for signing in with cookies.
	cookieSignIn string
	// Where the session and media are.
	folder string
}

func main() {
	if len(os.Args) < 3 {
		fmt.Fprintln(os.Stderr, "usage: harness-message-bridges <service> <folder> [link]")
		os.Exit(2)
	}
	if err := run(os.Args[1], os.Args[2], len(os.Args) > 3 && os.Args[3] == "link"); err != nil {
		fmt.Fprintln(os.Stderr, err)
		emit(harnessEvent{Type: "state", State: "disconnected", Error: err.Error()})
		os.Exit(1)
	}
}

func run(serviceName, folder string, link bool) error {
	// The session gives access to the account.
	syscall.Umask(0o077)
	media := filepath.Join(folder, "media")
	session := filepath.Join(folder, "session.db")
	if link {
		if err := removeSession(folder); err != nil {
			return err
		}
	}
	if err := os.MkdirAll(media, 0o700); err != nil {
		return err
	}
	service, err := newService(serviceName)
	if err != nil {
		return err
	}
	// stdout carries the events, so the log goes to stderr.
	log := zerolog.New(os.Stderr).Level(zerolog.WarnLevel).With().Timestamp().Logger()
	db, err := dbutil.NewWithDialect("file:"+session+"?_txlock=immediate", "sqlite3-fk-wal")
	if err != nil {
		return err
	}
	db.Owner = "harness-message-bridges"
	connector := newConnector(media)
	bridge := bridgev2.NewBridge(networkid.BridgeID(serviceName), db, log, settings(), connector, service.network, func(*bridgev2.Bridge) bridgev2.CommandProcessor { return noCommands{} })
	linked = !link
	if err := bridge.Start(context.Background()); err != nil {
		return err
	}
	p := &program{bridge: bridge, connector: connector, cookieSignIn: service.cookieSignIn, folder: folder}

	lines := bufio.NewScanner(os.Stdin)
	lines.Buffer(nil, 32<<20)
	for lines.Scan() {
		var c command
		if err := json.Unmarshal(lines.Bytes(), &c); err != nil {
			fmt.Fprintln(os.Stderr, "unreadable command")
			continue
		}
		go p.answer(c)
	}
	if p.signIn != nil && link && !linked {
		p.signIn.Cancel()
	}
	bridge.Stop()
	return nil
}

func removeSession(folder string) error {
	for _, old := range []string{"session.db", "session.db-wal", "session.db-shm", "media"} {
		if err := os.RemoveAll(filepath.Join(folder, old)); err != nil {
			return err
		}
	}
	return nil
}

func settings() *bridgeconfig.BridgeConfig {
	return &bridgeconfig.BridgeConfig{
		// Messages that start with this are commands to a bridge, so it is one nobody types.
		CommandPrefix:         "\u0000",
		PrivateChatPortalMeta: true,
		PortalEventBuffer:     64,
		Permissions:           bridgeconfig.PermissionConfig{string(userAddress): &bridgeconfig.Permissions{SendEvents: true, Login: true, DoublePuppet: true}},
		Backfill:              bridgeconfig.BackfillConfig{Enabled: true, MaxInitialMessages: 50, MaxCatchupMessages: 500},
	}
}

type noCommands struct{}

func (noCommands) Handle(context.Context, id.RoomID, id.EventID, *bridgev2.User, string, id.EventID) {
}
