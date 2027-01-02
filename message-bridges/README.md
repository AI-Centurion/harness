# Message bridges

A program that links one messaging account and passes its messages to Harness, one JSON object per line over stdin and
stdout (`protocol.go`). It runs a [mautrix bridge](https://github.com/mautrix) with its Matrix side replaced: `connector.go`
and `account.go` turn what the bridge would send to a Matrix server into Harness's events. `services.go` lists the
services: Google Messages (texts from an Android phone) and Instagram.

`go.mod` replaces `github.com/imroc/req/v3` with the fork mautrix-meta (Instagram) needs; Go ignores the same line in
mautrix-meta's own `go.mod`.

## Licence

mautrix-gmessages and mautrix-meta are under the AGPL 3.0, so this program is too (`LICENSE`), unlike the rest of Harness (MIT). Harness
starts it as a separate program. Take legal advice before shipping it with the app.
