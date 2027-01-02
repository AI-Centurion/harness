# Message bridges

A program that links an Instagram account and passes its direct messages to Harness, one JSON object per line over stdin
and stdout (`protocol.go`). It runs the [mautrix-meta](https://github.com/mautrix/meta) bridge with its Matrix side
replaced: `connector.go` and `account.go` turn what the bridge would send to a Matrix server into Harness's events.
`services.go` sets up the bridge for Instagram, the only service here.

Google Messages no longer runs here: Harness's own Rust program in `google-messages/` replaced it. Discord never ran
here: it has its own Rust program in `discord/`, free of the AGPL (see its README).

`go.mod` replaces `github.com/imroc/req/v3` with the fork mautrix-meta needs; Go ignores the same line in mautrix-meta's
own `go.mod`.

## Licence

mautrix-meta is under the AGPL 3.0, so this program is too (`LICENSE`), unlike the rest of Harness (MIT). Harness starts
it as a separate program. Take legal advice before shipping it with the app.
