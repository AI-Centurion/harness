# Discord helper

A program that signs in to a personal Discord account and passes its direct messages, group messages and server
mentions to Harness, one JSON object per line over stdin and stdout (`src/protocol.rs`). Harness starts it as
`harness-discord <folder> [link]`.

It is a small client of its own, over Discord's REST API (`src/rest.rs`) and gateway (`src/gateway/`). No library was
used for Discord itself: `mautrix-discord` is AGPL, and serenity and twilight are written for bot accounts.

## Licence

The helper is Harness's own code, under Harness's licence. Every library it uses, directly or not, allows that
(`cargo tree -p harness-discord -e normal --format "{p} {l}"`):

- MIT, Apache-2.0, or either: ureq, tungstenite, serde, serde_json, log, and most of their own libraries.
- rustls: Apache-2.0, ISC or MIT. ring: Apache-2.0 and ISC. rustls-webpki and untrusted: ISC.
- webpki-roots (Mozilla's root certificates): CDLA-Permissive-2.0.
- subtle: BSD-3-Clause. zerocopy: BSD-2-Clause, Apache-2.0 or MIT. memchr: Unlicense or MIT. unicode-ident: also
  Unicode-3.0.

None is GPL or AGPL. `deny.toml` at the top of the repository checks this on every build.
