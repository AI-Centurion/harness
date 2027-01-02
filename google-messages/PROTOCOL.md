# Google Messages for web: how a client talks to it

This file describes, in our own words, what a program must do to act as a "Google Messages for web" device for an Android phone: sign in with the phone's Google account, confirm with an emoji on the phone, keep a live connection, and read and send texts, photos and files. It is written so that Harness's own client can be built from it alone.

Nothing here was tried against Google's servers while writing it. It records what an open-source client does, at the version named in the pull request that added this file. Google can change any of it without notice.

**Unsure:** marks a point the source does not settle. Each one says what would settle it. [Points left unsure](#points-left-unsure) lists them all.

## Contents

1. [Who talks to whom](#1-who-talks-to-whom)
2. [Transport: addresses, headers, encodings, errors](#2-transport-addresses-headers-encodings-errors)
3. [Signing in with the Google account](#3-signing-in-with-the-google-account)
4. [The emoji confirmation](#4-the-emoji-confirmation)
5. [Google's bot check](#5-googles-bot-check)
6. [What to save, and signing in again](#6-what-to-save-and-signing-in-again)
7. [Keys and encryption](#7-keys-and-encryption)
8. [Requests to the phone and its replies](#8-requests-to-the-phone-and-its-replies)
9. [The live connection](#9-the-live-connection)
10. [Conversations](#10-conversations)
11. [Receiving messages](#11-receiving-messages)
12. [Photos and files](#12-photos-and-files)
13. [Sending texts, photos and files](#13-sending-texts-photos-and-files)
14. [Read state, edits, deletions, failures, reactions](#14-read-state-edits-deletions-failures-reactions)
15. [Worked examples](#15-worked-examples)
16. [Points left unsure](#points-left-unsure)
17. [Appendix: emoji lists](#appendix-emoji-lists)

## 1. Who talks to whom

- **The phone** runs the Google Messages app. It holds the real messages and does the actual sending over SMS, MMS or RCS.
- **The relay** is Google's instant-messaging service. The client never reaches the phone directly: it posts requests to the relay, addressed to the phone, and reads the phone's answers from a long-lived HTTP response (the "live connection", section 9).
- **The client** is our program. To the phone it looks like a browser tab of Google Messages for web.

Most traffic is end-to-end encrypted between client and phone with two 32-byte keys agreed during sign-in (section 7). The relay sees only the envelope.

There are two ways to pair a web client: scanning a QR code, or signing in with the phone's Google account and tapping an emoji. This file covers only the Google-account way, which is the one Harness uses. Where the QR way differs in something a client meets anyway, it is mentioned.

## 2. Transport: addresses, headers, encodings, errors

### 2.1 Addresses

| Purpose | Method and address |
|---|---|
| Account configuration | `GET https://messages.google.com/web/config` |
| Sign-in and device list | `POST https://instantmessaging-pa.clients6.google.com/$rpc/google.internal.communications.instantmessaging.v1.Registration/SignInGaia` |
| Access token refresh | `POST https://instantmessaging-pa.clients6.google.com/$rpc/google.internal.communications.instantmessaging.v1.Registration/RegisterRefresh` |
| Live connection | `POST <messaging host>/$rpc/google.internal.communications.instantmessaging.v1.Messaging/ReceiveMessages` |
| Send a request to the phone | `POST <messaging host>/$rpc/google.internal.communications.instantmessaging.v1.Messaging/SendMessage` |
| Acknowledge received items | `POST <messaging host>/$rpc/google.internal.communications.instantmessaging.v1.Messaging/AckMessages` |
| Upload a file | `POST https://instantmessaging-pa.googleapis.com/upload`, then the address that answer gives |
| Download a file | `GET https://instantmessaging-pa.googleapis.com/upload` |
| Bot check challenge | `POST https://waa-pa.googleapis.com/$rpc/google.internal.waa.v1.Waa/Create` |

The messaging host is `https://instantmessaging-pa.clients6.google.com` for a client signed in with a Google account (it has cookies), and `https://instantmessaging-pa.googleapis.com` for a QR-paired one. The QR way also uses `…/instantmessaging.v1.Pairing/` with `RegisterPhoneRelay`, `RefreshPhoneRelay`, `GetWebEncryptionKey` and `RevokeRelayPairing` on the googleapis host; a Google-account client needs none of them.

### 2.2 Headers on every request to the relay

The client presents itself as Chrome on an Android tablet. These values travel on the wire and are copied from what the open-source client sends; Google checks at least some of them.

| Header | Value |
|---|---|
| `user-agent` | `Mozilla/5.0 (Linux; Android 14) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/152.0.0.0 Safari/537.36` |
| `sec-ch-ua` | `"Google Chrome";v="152", "Chromium";v="152", "Not-A.Brand";v="24"` |
| `sec-ch-ua-mobile` | `?1` |
| `sec-ch-ua-platform` | `"Android"` |
| `x-user-agent` | `grpc-web-javascript/0.1` |
| `x-goog-api-key` | `AIzaSyCA4RsOZUFrm9whhtGosPlJLmVPnfSHKz8` |
| `origin` | `https://messages.google.com` |
| `referer` | `https://messages.google.com/` |
| `sec-fetch-site` | `cross-site` |
| `sec-fetch-mode` | `cors` |
| `sec-fetch-dest` | `empty` |
| `accept` | `*/*` |
| `accept-language` | `en-US,en;q=0.9` |
| `content-type` | `application/json+protobuf` (see 2.4), or `application/x-protobuf` for the QR-only calls |
| `cookie` | every saved Google cookie (2.3) |
| `authorization` | `SAPISIDHASH …` (2.3), whenever a `SAPISID` cookie is saved |

The API key is a public value built into Google's web page, not a secret of any user.

The configuration `GET` sends the same headers except `x-user-agent`, `origin` and `content-type`, and uses `sec-fetch-site: same-origin`.

**Unsure:** whether the browser version in `user-agent` and `sec-ch-ua` must stay close to current Chrome. The source bumps it from time to time. Settle by watching whether sign-in starts failing with an old value.

### 2.3 Cookies and the authorization header

Sign-in needs these cookies of the phone's Google account. They are set once the user has signed in at `https://accounts.google.com/AccountChooser?continue=https://messages.google.com/web/config` and the browser has arrived at `messages.google.com`.

| Cookie | Set for | Needed |
|---|---|---|
| `SID` | `.google.com` | yes |
| `HSID` | `.google.com` | yes |
| `SSID` | `.google.com` | yes |
| `APISID` | `.google.com` | yes |
| `SAPISID` | `.google.com` | yes |
| `OSID` | `messages.google.com` | yes |
| `__Secure-1PSIDTS` | `.google.com` | when the account has it |

All saved cookies go on every request, whatever the host.

The `authorization` header proves knowledge of `SAPISID` without sending it twice. Take the current time in whole seconds since 1970 (`T`). Make the text `T`, one space, the `SAPISID` value, one space, `https://messages.google.com`. Its SHA-1 digest in lower-case hex is `H`. The header is `SAPISIDHASH T_H`, with an underscore between the two. [Example 7](#example-7-the-authorization-header).

Google rotates cookies. After every response that was not redirected, apply its `Set-Cookie` headers to the saved cookies: replace values, and drop a cookie whose `Max-Age` is negative or whose `Expires` is in the past. Do not save the result if it would lose one of the needed cookies; keep the old set instead. Save the updated cookies with the session (section 6).

### 2.4 Body encodings

Two encodings are used.

**Binary protobuf** (`application/x-protobuf`): standard protocol buffers. Only the QR-only calls use it at the HTTP level, but many fields inside other messages hold binary protobuf bytes too: the phone's replies, the encrypted payloads, the file upload start.

**JSON array form** (`application/json+protobuf`): every other HTTP body, sent and received. A message is written as a JSON array:

- The array has one slot per field number up to the highest field number the message defines. Field *N* sits at index *N* − 1.
- An unset field is `null`. A field holding its zero value (empty string, 0, false) counts as unset and is also `null`.
- A nested message is a nested array, built the same way. A message with no fields, or a present message with nothing set, is `[]`.
- A repeated field is a JSON array of its values. An empty repeated field is `null`.
- Numbers, including 64-bit ones and enums, are JSON numbers. When reading, accept a number sent as a string too.
- Booleans are `true` and `false`. When reading, accept `1` and `0` too.
- `bytes` fields are standard base64 with padding.
- Some fields are marked in the tables below as **binary inside JSON**. Their value is the standard base64 of the field's content written as binary protobuf (for a message), or of the string's bytes (for a string). For a repeated field, each element is encoded this way.
- When reading, the last element of an array may be a JSON object such as `{"12": …}`. It carries fields beyond the array's length, keyed by field number as text. A reader must accept and may ignore it.

Example: a message with field 1 = `"a"`, field 3 = 5 and highest field number 4 is `["a",null,5,null]`.

**Unsure:** whether the relay accepts arrays shorter than the highest field number (trailing `null`s left out). The source always pads. Settle by trying a short array.

### 2.5 Errors and retries

An error response from the relay has a non-2xx status and a JSON-array body:

| Field | Type | Meaning |
|---|---|---|
| 1 | int64 | Error kind, numbered like gRPC status codes |
| 2 | string | Human-readable message |
| 3 | repeated message | Details, each {1 string: a type address; 2 message: {1 int64: an error code of the relay's own}} |

Known cases:

| Kind (field 1) | Detail | Meaning | What to do |
|---|---|---|---|
| 5, message "Requested entity was not found." | type `type.googleapis.com/google.internal.communications.instantmessaging.v1.TachyonError` | This web client is no longer paired | Treat as signed out |
| 16 | | The cookies have stopped working | Treat as signed out |
| 7, message "The caller does not have permission" | no relay code | The account cannot use this way of pairing: a Google Workspace or supervised account. Also seen on `SendMessage` when unpaired (three in a row) | Stop sign-in; after three in a row on `SendMessage`, treat as signed out |
| 7 | relay code 49 | Google wants the bot check (section 5) | Run the bot check and retry sign-in once |

Retry a request whose response status is 500 or above, at most three attempts in all, waiting one second after the first failure and two after the second. Never retry the live connection this way: it has its own reconnect rules (9.6). Give up on any response whose headers have not arrived within 30 seconds, except the live connection, which may stay open for up to 30 minutes.

## 3. Signing in with the Google account

Sign-in takes these steps, in this order. The numbered subsections give the details.

1. Fetch the account configuration with the cookies (3.1).
2. Make fresh keys: the refresh key, and two 32-byte random keys that the pairing will later replace (3.2).
3. Call `SignInGaia` to get an access token and the list of the account's devices, running the bot check if Google asks for it (3.3, section 5).
4. Choose the phone (3.4).
5. Open the live connection (section 9), so that the phone's answers can arrive.
6. Send the first pairing message to the phone (3.5) and wait for its answer (3.6).
7. Work out the emoji and show it to the user (section 4).
8. Send the second pairing message and wait until the user has tapped an emoji on the phone (3.7).
9. On success, derive the request keys (7.3), save the session (section 6), and start normal operation (9.5).

### 3.1 The account configuration

`GET https://messages.google.com/web/config` with the cookies. The answer is a JSON array in the array form (2.4):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Web app version, starting with a date as `YYYYMMDD` |
| 2 | string | Server version |
| 3 | repeated message | Feature switches, each {1 string key, 2 int32 value, …} |
| 4 | message | More feature switches: {1 repeated {1 string key, 2 {2 int32 value, or 3 string value}}} |
| 5 | message | The account: {2 string email address, 4 string device ID} |
| 7 | string | Country code |
| 9 | int64 | When the answer was made, in milliseconds |

- The **device ID** in field 5.4 is a UUID. It becomes this client's **session ID** and is saved (section 6).
- An empty email address in field 5.2 means the cookies did not sign anyone in. Stop and ask the user to sign in again.
- The bot check reads the email address and one feature switch from this answer (section 5).

### 3.2 Fresh keys

- **Refresh key**: a new ECDSA key pair on curve P-256. Its public half is registered during sign-in, and it signs every later token refresh (7.5).
- **Request keys**: an AES key and an HMAC key, 32 random bytes each. The pairing replaces both (7.3); until then they are placeholders.

### 3.3 `SignInGaia`

A JSON-array `POST` to the sign-in address (2.1) with the headers of 2.2.

Request:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | Request header, below |
| 2 | message | Sign-in details, below |
| 3 | int32 | 1 only when asking for the device list without signing in (3.8); otherwise unset |
| 4 | string | `GDitto` |

Request header, used in many requests (call it the **request header**):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | A new random UUID for each request, lower-case with dashes, unless a section says otherwise |
| 3 | string | `GDitto` for a Google-account client. The QR way uses `Bugle`. Left unset in a few places said below |
| 6 | bytes | The access token (7.4); unset before the first one arrives |
| 7 | message | Web app version: {3 int32 year 2026, 4 int32 month 9, 5 int32 day 2, 7 int32 4, 9 int32 6} |

**Unsure:** what the web app version fields 7 and 9 mean. They are sent as fixed numbers. Settle by comparing with what the current web app sends.

Sign-in details (field 2):

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {1 int32 = 3, 2 string = `messages-web-` followed by the 16 bytes of the session ID in lower-case hex, with no dashes}. [Example 8](#example-8-the-device-name-sent-at-sign-in) |
| 36 | message, **binary inside JSON** | {3 bytes: the refresh key's public half, in the standard "SubjectPublicKeyInfo" DER form, 91 bytes for P-256} |
| 39 | message | Bot check answer, only when retrying after the bot check: {1 string token, 2 bytes salt, 3 int32 = 1, 4 int32 = 1} (section 5) |

Extra headers: when the request carries a bot check answer, replace `user-agent`, `sec-ch-ua`, `sec-ch-ua-mobile` and `sec-ch-ua-platform` with the values the browser reported alongside that answer (section 5).

Reply:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {2 uint64, 4 int64}; not used |
| 2 | string, **binary inside JSON** | Probably this browser's own registration ID; not used |
| 3 | message | Device data, below |
| 4 | message | Access token: {1 bytes token, 2 int64 lifetime in microseconds} |

Device data (field 3):

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {1 message: a device address {1 int64 user number, 2 string source ID, 3 string network}} |
| 2 | repeated message | Registrations, list A: {1 string, **binary inside JSON**: registration ID; 4 int32 kind, where 1 marks a phone; 5 string language; 7 uint64 a number} |
| 3 | repeated message | Registrations, list B: {1 string, **binary inside JSON**: registration ID; 3 int32 device type, where 1 and 4 are Android phones; 4 int32; 7 int64 last seen, microseconds since 1970; 8 message, **binary inside JSON**: {1 int32; 2 uint64 phone ID; 3 bytes; 4 int32}} |

What to keep from the reply:

- **Browser address**: the device address in 3.1.1, as given.
- **Phone address**: the same device address with its source ID turned to lower case. Every request to the phone is addressed to it.
- **Access token** and its lifetime (7.4). A lifetime of 0 means 24 hours.

Errors: see 2.5. Kind 7 with relay code 49 starts the bot check (section 5). Kind 7 without that code means the account cannot pair this way.

### 3.4 Choosing the phone

An account may list several devices. Build the candidate list like this:

1. From list B, take each entry whose registration ID is non-empty and not yet taken, whose device type is 1 or 4, whose field 8.1 is not 0, and which has either a phone ID (8.2) that is not 0 or an entry in list A with the same registration ID whose field 7 is not 0.
2. Then from list A, add each entry whose kind is 1 and whose registration ID is not yet taken. These have no phone ID and no last-seen time.

Then:

- No candidates: stop with "no phone found on this account". The phone may have no Google Messages, or "Device pairing" may be off.
- Several: order them so the one active most recently (largest field 7) comes first.
- **First sign-in** (no phone ID saved): take the first candidate. **Unsure:** which one to try when that phone does not answer and there are others. The source moves on to the next candidate on a later attempt. Settle with an account that has two phones.
- **Signing in again** (a phone ID is saved): take the candidate with that phone ID. If none has it, take the candidate with the highest phone ID, but only if that ID is higher than the saved one, higher than the time of the last pairing in milliseconds since 1970, and its last-seen time is within the last 48 hours. Otherwise stop with "the paired phone was not found".

**Unsure:** the phone ID behaves like a registration time in milliseconds, which is why it is compared with the pairing time. Settle by comparing it with the date the phone installed or reset Google Messages.

The chosen candidate's registration ID is the **destination ID**. Save it, with its phone ID.

### 3.5 First pairing message: the client's opening

Pairing uses Google's open-source UKEY2 handshake, with P-256 keys and SHA-512 commitments. The relay carries it as an unencrypted request to the phone (section 8).

1. Make a new **pairing key**: an ECDH key pair on P-256, used only for this attempt.
2. Build the **closing message**, which is sent later in 3.7, now, because the opening commits to it:
   - Public key description: {1 int32 = 1 (P-256), 2 message {1 bytes x, 2 bytes y}}. Here x and y are each the 32-byte big-endian coordinate with one zero byte in front, 33 bytes in all.
   - Closing body: {1 message: the public key description}.
   - Closing message: {1 int32 = 4 (closing), 2 bytes: the closing body as binary protobuf}. Keep its binary form.
3. Build the **opening message**:
   - Opening body: {1 int32 = 1 (version), 2 bytes: 32 random bytes, 3 repeated message: one entry {1 int32 = 100 (P-256 with SHA-512), 2 bytes: SHA-512 of the closing message's binary form}, 4 string `AES_256_CBC-HMAC_SHA256`}.
   - Opening message: {1 int32 = 2 (opening), 2 bytes: the opening body as binary protobuf}. Keep its binary form; it is part of the key agreement.
4. Make a new random UUID: the **pairing attempt ID**. Note the current time in milliseconds.
5. Wrap the opening in the **pairing container** (binary protobuf):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Pairing attempt ID |
| 2 | message | Browser description: {1 string user agent, 2 int32 browser kind: 1 = other, 3 string the name the phone shows for this device (Harness sends `Harness`), 6 int32 device kind: 2 = tablet} |
| 3 | int64 | The time from step 4, in milliseconds |
| 4 | bytes | The opening message's binary form |
| 5 | int32 | Emoji list version offered: 1 |
| 6 | int32 | Key derivation version offered: 1 |

6. Send it to the phone as described in section 8, with: action 44, the container in the **unencrypted** data field, message kind 20, a time-to-live of 300 seconds (300 000 000 microseconds), and the destination ID as the only destination.
7. Wait up to 20 seconds for the phone's answer. If it does not come, send the cancel message (3.9). Tell the user the phone did not answer, and add that it has not been seen for over 48 hours when its last-seen time says so.

### 3.6 The phone's answer

The answer arrives on the live connection as a reply to the request (8.3). Its **unencrypted** data field holds a binary pairing answer:

| Field | Type | Meaning |
|---|---|---|
| 1 | int32 | Error kind; 0 when fine |
| 2 | enum | Error code, see 3.7; 0 when fine |
| 3 | int32 | Not used |
| 4 | string | A session UUID; not used |
| 5 | bytes | The phone's UKEY2 message |
| 6 | int32 | Emoji list version the phone chose: 0 or 1 |
| 7 | int32 | Key derivation version the phone chose: 0 or 1 |
| 8 | bytes | In the answer to the closing only: encrypted extra data (7.6) |

Field 5 must be a UKEY2 message {1 int32 = 3 (phone's opening), 2 bytes body}. The body must be {1 int32 version = 1, 2 bytes random = exactly 32 bytes, 3 int32 = 100, 4 public key description as in 3.5}. Refuse anything else, and send the cancel message.

The phone's x and y may be 33 bytes with a leading zero byte, or 32 bytes. Drop the leading zero; refuse a first byte that is not zero or a coordinate longer than 32 bytes after that.

Keep field 5's bytes exactly as received: they are part of the key agreement (7.2). Then work out the emoji (section 4).

### 3.7 Second pairing message: the closing

After showing the emoji, send the closing message built in 3.5 step 2:

- Same pairing container, with the same attempt ID, browser description and start time, but field 4 = the closing message's binary form, fields 5 and 6 unset, and:

| Field | Type | Meaning |
|---|---|---|
| 8 | string | The required notice, exactly: `This is an undocumented API. Use or access of undocumented Google APIs without express authorization is prohibited per the Google API Terms of Service (https://developers.google.com/terms).` |

- Send as in 3.5 step 6, but with action 45 and message kind 2.
- Wait for the answer without a time limit of our own: it comes when the user taps an emoji on the phone, or when the phone gives up. The client may offer the user a cancel button, which sends the cancel message (3.9).

The answer has the layout of 3.6. If field 1 or field 2 is not 0, the pairing failed:

| Code (field 2) | Meaning | Tell the user |
|---|---|---|
| 5 | The user tapped the wrong emoji | Wrong emoji; try again |
| 7 | The user cancelled on the phone | Cancelled on the phone |
| 2, 3, 6 | The request was too old, arrived too late, or the user did not answer in time | Timed out; try again |
| 10, 23 | A newer pairing attempt replaced this one | Another sign-in replaced this one |
| 27 | The user said on the phone that this sign-in is not theirs | Refused on the phone |
| any other | Other failures; the full list is below | Pairing failed, with the number |

Other codes the phone may send: 1 UKEY2 alert, 4 invalid user, 8 other UKEY2 error, 9 emoji download failed, 11 and 12 missing parts on the phone, 13 wrong UKEY2 message kind, 14 ended in a state the phone could not classify, 15 phone not waiting for a confirmation, 16 a UKEY2 step arrived empty, 17 opening timed out, 18 closing timed out, 19 unknown, 20 to 22 the web side cancelled or left, 24 handshake error, 25 emoji list version mismatch, 26 cancelled on the web side, 28 key derivation version mismatch, 29 to 31 backup key problems, 32 to 35 client attestation missing or mismatched, or the answer came from an unexpected phone.

On success (both 0):

1. Derive the request keys from the key agreement (7.3), using the key derivation version from the **first** answer (3.6 field 7).
2. If field 8 is present, decrypt it (7.6). It may hold a device ID for the phone; nothing depends on it.
3. Save the session (section 6): pairing attempt ID, phone ID, the pairing time, destination ID, request keys, access token, refresh key, addresses, session ID and cookies.
4. Start normal operation (9.5).

### 3.8 Checking that the phone is still there

Later, the client can ask whether the paired phone still exists on the account without signing in again. Call `SignInGaia` with field 3 = 1, no refresh key and no bot check answer, and build the candidate list of 3.4. If the list is empty, assume all is well. Otherwise the phone is still there if a candidate has the saved destination ID, or the saved phone ID. A candidate with a phone ID higher than the saved one means another phone has signed in to the account since. The source uses this to explain to the user why the connection stopped.

### 3.9 Cancelling and unpairing

- **Cancel a pairing attempt**: send a request to the phone with action 47, the pairing attempt ID as the request ID (8.1), no data at all, unencrypted, message kind 20, time-to-live 300 seconds. Do not wait for an answer; allow 5 seconds for the send itself. Send it at most once per attempt.
- **Unpair** (the user removes this device): send a request with action 46 and, as encrypted data, {1 string: the saved pairing attempt ID}. Do not wait for an answer. Then delete the saved session. The phone also lets the user remove the device from its own "Device pairing" screen, which the client learns about as in 9.7.

## 4. The emoji confirmation

After 3.6, both sides can compute the same short number from the key agreement, and each shows it as an emoji. The user confirms the pairing by tapping, on the phone, the emoji the client shows.

1. Compute the 32-byte **authentication value** as in 7.2.
2. Read its first 4 bytes as an unsigned big-endian 32-bit number.
3. Take that number modulo the length of the list the phone chose in 3.6 field 6: the version 0 list has 305 entries, the version 1 list 308. Refuse any other version.
4. The entry at that index (counting from 0) is the emoji. Both lists are in the [appendix](#appendix-emoji-lists). [Example 1](#example-1-key-agreement-and-the-emoji) works one through.

Notes:

- The version 0 list contains 🍞 twice, at indexes 133 and 288. Both must stay, or the indexes after the first would shift.
- The version 1 list is the version 0 list with the second 🍞 removed, 14 entries added at the end, and 10 entries taken out.
- A few entries are several code points joined with U+200D. No entry carries the emoji variation selector U+FE0F. Show the text exactly as listed; a display may add its own styling.
- An image of an emoji can be had from `https://fonts.gstatic.com/s/e/notoemoji/latest/<code points>/emoji.svg`, where the code points are lower-case hex without leading zeros, joined with `_`. This is optional.

Time limits: the opening must be answered within 20 seconds (3.5). The pairing requests have a time-to-live of 5 minutes at the relay. The phone itself ends the wait with code 6 when the user does not answer.

**Unsure:** how long the phone waits for the tap. Settle by timing it on a phone.

## 5. Google's bot check

### When it is asked

`SignInGaia` (3.3) fails with error kind 7 and relay code 49 when Google wants proof that a real browser is signing in. Only some accounts get it. Google does not say what triggers it. The source always waits for the error rather than running the check up front.

### What the client must do

The check must run as a script in a real browser page at `https://messages.google.com/web/config`, with the account's cookies. In Harness that is the sign-in window, already open at that page. The script must, within 25 seconds:

1. Read the configuration (3.1). The page's own text is that JSON; otherwise fetch `/web/config` with credentials. Take the email address (field 5.2). Among the switches in field 4.1, each {1 key, 2 {3 string value}}, find the one whose key is `E7HgEf`: its string value is the **challenge request key**. In the JSON array, that is element 3, then element 0, then the entry whose element 0 is `E7HgEf`, then its element 1, then element 2. If either value is missing, report an error.

2. `POST` to the bot check challenge address (2.1) with headers `Content-Type: application/json+protobuf`, `X-Goog-Api-Key: AIzaSyBGb5fGAyC-pRcRU6MUHb__b_vKha71HRE` and `X-User-Agent: grpc-web-javascript/0.1`, and the body `["<challenge request key>"]`, a JSON array of that one string.
3. The answer is a JSON array. The challenge is its first element. If that is empty and the second element is a string, the challenge is hidden there: decode the string from base64, add 97 to each byte modulo 256, read the result as UTF-8 and parse it as JSON.
4. From the challenge, take the interpreter script's address (index 2, then index 3 within it), the program text (index 4), and the name of the global object the interpreter creates (index 5). Resolve the address against `https://www.google.com`.
5. Unless that global already exists, load the interpreter script into the page. The page may enforce Trusted Types, in which case the address must go through a policy.
6. Call the global object's method `a` with these nine arguments: the program text; a function that receives the result; `true`; `undefined`; an empty function; a list of two empty lists; `undefined`; `false`; and a list of four empty functions. The result handed to the function is itself a function: call it the **snapshot function**.
7. Make a salt: a random UUID in upper case.
8. Compute two lower-case hex SHA-256 digests: of the email address followed directly by the salt, and of the salt alone.
9. Call the snapshot function with a function that receives the token, and a one-element list holding an object with two properties: `selfId` = the first digest and `salt` = the second. The token arrives as a string.
10. Report to the client: the token, the salt as text, and the browser's own user agent and client hints, that is, the brand list written like a `sec-ch-ua` header, `?1` or `?0` for mobile, and the platform in double quotes. Report an error text instead if any step failed or time ran out.

### What goes back, and where

The client retries `SignInGaia` once, with the bot check answer in field 2.39: {1 the token, 2 the salt as UTF-8 bytes, 3 = 1, 4 = 1}. The four browser headers are replaced with the reported values (3.3). If this second attempt also fails with relay code 49, or the script reported an error, stop. Tell the user the sign-in was blocked by Google's check; a later attempt, after using Google Messages on the phone for a while, may get through.

### How long an answer lasts

An answer is used once, for the one retry. **Unsure:** how long Google would accept it. Settle by retrying with an answer a few minutes old.

## 6. What to save, and signing in again

Save this after a successful pairing, and update it whenever it changes. It gives full access to the account's messages, so only the user should be able to read it.

| Item | Form | Changes |
|---|---|---|
| Request AES key | 32 bytes | never, until the next pairing |
| Request HMAC key | 32 bytes | never, until the next pairing |
| Refresh key | P-256 private key; the source keeps it as a JSON Web Key with `kty` `EC`, `crv` `P-256`, and `d`, `x`, `y` in unpadded base64url | never |
| Browser address | {user number, source ID, network} | never |
| Phone address | the same, source ID in lower case | never |
| Access token | bytes | at each refresh (7.4) |
| Access token expiry | time | at each refresh |
| Access token lifetime | microseconds | at each refresh |
| Session ID | UUID, from the configuration | never |
| Destination ID | UUID, from the chosen phone | at a pairing |
| Phone ID | unsigned 64-bit number | at a pairing |
| Pairing time | time | at a pairing |
| Pairing attempt ID | UUID | at a pairing |
| Cookies | name and value of each | whenever Google rotates them (2.3) |

**Starting again later** needs no sign-in: load the session, refresh the access token if due (7.4), and open the live connection (9.5).

**Signing in again** is needed when the session is rejected (2.5, 9.7). With cookies that still work, the client can repeat section 3 with the saved phone ID, so that the same phone is picked (3.4). The user must confirm a new emoji.

## 7. Keys and encryption

### 7.1 The keys

| Key | Type | Made by | Used for |
|---|---|---|---|
| Refresh key | ECDSA P-256 key pair | client, at sign-in (3.2) | signing token refreshes (7.5); its public half is registered at sign-in |
| Pairing key | ECDH P-256 key pair | client, per attempt (3.5) | the key agreement; thrown away afterwards |
| Phone's pairing key | ECDH P-256 public key | phone (3.6) | the key agreement |
| Shared secret | 32 bytes | both sides (7.2) | deriving the authentication value and the next-step value |
| Authentication value | 32 bytes | both sides (7.2) | the emoji |
| Next-step value | 32 bytes | both sides (7.2) | deriving the request keys |
| Request AES key | 32 bytes | both sides (7.3) | encrypting requests and replies (7.7); decrypting the extra data (7.6) |
| Request HMAC key | 32 bytes | both sides (7.3) | authenticating requests and replies (7.7) |
| Access token | opaque bytes | relay | proving the client's identity in every request header |
| File key | 32 random bytes per file | sender of the file | encrypting one file (12.3) |

All key derivations below use HKDF with SHA-256 (RFC 5869), extract and expand, with 32 bytes of output.

### 7.2 Key agreement

Inputs: the client's pairing private key, the phone's public key (3.6), the opening message's binary form as sent (3.5 step 3), and the phone's UKEY2 message exactly as received (3.6 field 5).

1. The raw ECDH result is the x coordinate of the shared point, 32 bytes.
2. **Shared secret** = SHA-256 of the raw result.
3. **Context** = the opening message's binary form followed directly by the phone's UKEY2 message bytes.
4. **Authentication value** = HKDF(input key = shared secret, salt = the 13 ASCII bytes `UKEY2 v1 auth`, info = context).
5. **Next-step value** = HKDF(input key = shared secret, salt = `UKEY2 v1 next`, info = context).

[Example 1](#example-1-key-agreement-and-the-emoji).

### 7.3 Request keys

Inputs: the next-step value, the key derivation version the phone chose (3.6 field 7), and this fixed 32-byte salt, a protocol constant:

`82aa55a0d397f88346ca1cee8d3909b95f13fa7deb1d4ab38376b8256da85510`

1. **Client part** = HKDF(input key = next-step value, salt = the fixed salt, info = ASCII `client`).
2. **Server part** = HKDF(input key = next-step value, salt = the fixed salt, info = ASCII `server`).

With version 0: the AES key is the client part and the HMAC key is the server part.

With version 1:

3. Give each part a 32-bit signed score. Start at 1. For each byte in order, read it as a signed value from −128 to 127, and set the score to 31 times the score plus that value, wrapping to a signed 32-bit number each time. This is the usual Java hash of a byte array.
4. Make 96 bytes: the fixed salt, then the part with the lower score, then the other part. If the scores are equal, put the server part first.
5. **Mixed value** = SHA-256 of those 96 bytes.
6. AES key = HKDF(input key = mixed value, salt = ASCII `Ditto salt 1`, info = ASCII `Ditto info 1`).
7. HMAC key = HKDF(input key = mixed value, salt = ASCII `Ditto salt 2`, info = ASCII `Ditto info 2`).

Refuse any other version, and cancel the attempt. [Example 2](#example-2-request-keys).

### 7.4 The access token

The relay gives an access token with a lifetime in microseconds, at sign-in (3.3) and at each refresh. A lifetime of 0 means 24 hours. Save the token, the lifetime, and the expiry (now plus the lifetime). The token goes in field 6 of every request header and in the envelope of every request to the phone (8.1).

Refresh it when less than one hour of its lifetime is left. Check on connecting and before each reopening of the live connection.

### 7.5 Refreshing the token

`POST` to the refresh address (2.1), JSON array form:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | Request header (3.3) with a new request ID and the current token. Field 3 is `GDitto` for a Google-account client, unset for a QR-paired one |
| 2 | message | The browser address |
| 3 | int64 | The current time in milliseconds since 1970, times 1000 (microseconds rounded down to the millisecond) |
| 4 | bytes | The signature, below |
| 13 | message | {9 message: `[]`; 23 message, optional: {1 int32 = 3, 102 message: push registration {1 string `messages_web`, 2 string push address, 3 string p256dh key, 4 string auth secret, each key in base64url}}} |
| 16 | int32 | 2 |

The signature: make the text of the request ID (the same one as in field 1), a colon, and the number in field 3 in decimal. Sign it with the refresh key using ECDSA over P-256 with SHA-256. Write the signature in the usual ASN.1 DER form (a sequence of two integers, about 70 to 72 bytes). [Example 4](#example-4-signing-a-token-refresh).

The push registration is only for receiving web push notifications while the live connection is closed; leave field 23 out if none is used.

Reply: field 2 is the access token message {1 bytes token, 2 int64 lifetime}. A reply without a token is an error. Status 401, 403 or 404 means the session is no longer valid: treat it as signed out. Retry other failures on the next check.

### 7.6 The extra data after pairing

The answer to the closing (3.7) may carry field 8. It is AES-256-GCM under the new AES key: the first 12 bytes are the nonce, and the rest is ciphertext with the 16-byte tag at the end, with no associated data. It decrypts to {1 bool, 2 bytes a key, 3 string a device ID, 4 string a salt for logging}. The source only reads the device ID, in lower case, to name the login. Failure to decrypt is not fatal.

### 7.7 Encrypting requests and replies

Every encrypted payload between client and phone uses AES-256 in counter mode followed by HMAC-SHA256, with the request keys.

To encrypt a payload (binary protobuf):

1. Pick 16 random bytes: the counter block. The whole block is the initial counter, incremented as one 128-bit big-endian number, as in the usual AES-CTR.
2. Encrypt the payload with AES-256-CTR under the AES key. The ciphertext is as long as the payload.
3. Compute HMAC-SHA256 under the HMAC key over the ciphertext followed by the counter block.
4. The result is ciphertext, then counter block, then the 32-byte HMAC.

To decrypt: refuse input shorter than 48 bytes. Split off the last 32 bytes as the HMAC and check it, in constant time, over everything before it. Only then take the 16 bytes before the HMAC as the counter block and decrypt the rest. [Example 3](#example-3-encrypting-a-request).

## 8. Requests to the phone and its replies

### 8.1 Sending a request

Every request to the phone is a `POST` to `SendMessage` (2.1), JSON array form, holding an **envelope**:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | The phone address |
| 2 | message | Routing: {1 string request ID; 2 int32 = 19; 12 bytes: the inner request as binary protobuf; 23 message {1 message `[]`, 2 int32 message kind}} |
| 3 | message | {1 string request ID; 6 bytes access token; 7 message web app version (3.3)} |
| 5 | int64 | Time-to-live in microseconds: the access token's lifetime, or a value a section gives; unset for the "take over" request (9.5) |
| 9 | repeated string, **binary inside JSON** | Destinations: for a Google-account client, one entry, the destination ID as text |

Inner request (binary protobuf, inside field 2.12):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | The request ID again |
| 2 | enum | The action, see the table below |
| 3 | bytes | Unencrypted data: binary protobuf, only for the pairing messages (3.5, 3.7) |
| 5 | bytes | Encrypted data: the request's body as binary protobuf, encrypted as in 7.7 |
| 6 | string | The session ID: the one from 9.5 once running, or the saved one before |

- The request ID is a new random UUID per request, unless a section says otherwise. It is how the reply is found (8.3).
- Message kind is 2 for ordinary requests, 20 for the pairing opening and cancel (3.5, 3.9), and 16 for the first conversation listing after connecting (9.5).
- A request with no body sends neither field 3 nor field 5.

The relay's answer to the `POST` only confirms delivery to the relay: {1 {2 string}, 2 string time}. The phone's real answer comes on the live connection.

Three `SendMessage` errors in a row of kind 7 "The caller does not have permission" mean the client is unpaired (2.5).

### 8.2 Actions

| Number | Action | Body sent | Reply body |
|---|---|---|---|
| 1 | List conversations | 10.1 | 10.1 |
| 2 | List messages of a conversation | 11.3 | 11.3 |
| 3 | Send a message | 13.1 | 13.1 |
| 9 | Get or create a conversation with given numbers | not covered | |
| 10 | Mark read | 14.1 | none awaited |
| 11 | (from phone) Is the browser there? | | |
| 12 | Typing | 14.5 | |
| 14 | (from phone) Alert | | |
| 15 | Change a conversation (archive, mute, delete) | not covered | |
| 16 | Take over and receive updates | none (9.5) | a stream of updates |
| 17 | Answer "is the browser there?" | none | none |
| 22 | Ping the phone | 9.4 | {} |
| 23 | Delete a message | 14.3 | {2 bool success} |
| 25 | Resend a failed message | {2 string message ID} | |
| 31 | Is Google Messages the default SMS app? | none | {1 bool} |
| 36 | Get the full-size photo | 12.6 | {1 message} |
| 38 | Send a reaction | 14.4 | {1 bool success} |
| 43 | Get one conversation | {1 string conversation ID} | {1 conversation} |
| 44 | Pairing opening | 3.5 | 3.6 |
| 45 | Pairing closing | 3.7 | 3.6 |
| 46 | Unpair | 3.9 | none |
| 47 | Cancel pairing | none | none |

Other numbers exist (contacts, stickers, settings, group changes) and are not needed here.

### 8.3 Receiving a reply

Replies and updates arrive as items on the live connection (9.2). An item from the phone carries a **delivery**:

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Delivery ID: acknowledge it (9.3) |
| 2 | enum | Route: 19 data from the phone, 14 pairing news (QR way), 7 Google-account news |
| 5 | enum | Message kind |
| 8 | message | Phone address |
| 9 | message | Browser address |
| 12 | bytes | The data, as binary protobuf: for route 19, the phone's data below |
| 21 | string | Time |

The phone's data (route 19):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | The request ID this answers; for updates, the ID of the take-over request (9.5) |
| 3 | int64 | Time |
| 4 | enum | Action (8.2) |
| 5 | bytes | Unencrypted data |
| 8 | bytes | Encrypted data (7.7) |
| 11 | bytes | Second encrypted data: decrypts to {2 {1 string account, 2 bool enabled}}, a change of the account on the phone |

Handling, in order:

1. Acknowledge the delivery ID, whatever happens next.
2. Drop a delivery whose data carries only unencrypted data and whose action is not 44 or 45. For a Google-account client these are leftovers of the QR way.
3. Decrypt field 8 if present. If decryption fails, drop the item. If 20 items in a row fail to decrypt, all from the expected phone, the phone no longer has our keys: treat it as signed out (9.7).
4. Drop exact repeats: keep the last 8 pairs of (delivery ID, SHA-256 of the decrypted data) and ignore an item equal to one of them. The relay sometimes sends the same item again.
5. If a request with this request ID is waiting, hand it the decoded answer. Otherwise, if the action is 16, it is an update (9.5). Other unmatched items can be dropped.

Waiting for a reply:

- Give up after 60 seconds with "the phone is not responding".
- For a request the user made (sending, downloading), if no reply has come after 5 seconds, ping the phone at once (9.4) to find out sooner whether it is reachable.
- When the live connection closes, fail all waiting requests with "connection closed".

## 9. The live connection

### 9.1 Opening it

`POST` to `ReceiveMessages` (2.1), JSON array form:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | Request header (3.3): field 1 is one request ID kept for as long as this client runs, across reopenings; field 3 `GDitto`; the current token |
| 4 | message | {2 message `[]`} |

The response stays open and streams items. Refresh the token first if due (7.4).

- Status 401 or 403: the session is no longer valid; treat it as signed out (9.7).
- Other status 400 or above, or a network error: reconnect (9.6).

### 9.2 Framing

The response body is one JSON array that never ends while the connection lasts:

1. The body starts with `[[`. Skip those two characters.
2. Then come items, each a JSON array. The second and later items are each led by a comma.
3. Read chunks as they arrive and collect them until the collected text, less a leading comma, parses as one complete JSON array. That array is one item. Clear the collection and go on.
4. `]]` on its own ends the stream.
5. If no data at all arrives for 1 minute, close the connection and reconnect.

Each item is an array in the array form:

| Field | Type | Meaning |
|---|---|---|
| 2 | message | A delivery from the phone (8.3) |
| 3 | message `[]` | Heartbeat from the relay; nothing to do |
| 4 | message | Start of stream: {1 int32 count}. The first *count* deliveries that follow are old ones the relay is sending again. Mark them as old: acknowledge them, and handle them without treating them as new events |
| 5 | message `[]` | Start of reading; nothing to do |

### 9.3 Acknowledgements

Every delivery ID must be acknowledged, or the relay sends the delivery again. Collect IDs and send them every 5 seconds with a `POST` to `AckMessages` (JSON array form):

| Field | Type | Meaning |
|---|---|---|
| 1 | message | Request header (3.3) with a new request ID |
| 2 | message | `[]` |
| 4 | repeated message | One per ID: {1 string delivery ID, 2 message the browser address} |

If the `POST` fails, put the IDs back for the next round, keeping at most 1024.

### 9.4 Keep-alives: pinging the phone

The relay sends its own heartbeats (9.2), but the phone can be off or offline while the connection is fine. To notice, the client pings the phone: action 22 with the body {2 bool true}. It expects any reply within 60 seconds, or 10 seconds when the ping was triggered by a slow user request (8.3).

How often:

- Regularly every 20 minutes (Harness's setting; the client's own default is 1 minute), and at once when the connection opens.
- After a missed ping, retry after 1 minute, doubling each time up to 64 minutes.
- After 2 missed pings in a row, send the take-over request again (9.5). After 3, reconnect.
- If the very first ping after starting gets no reply, tell the user at once that the phone is not responding. After that, tell them only once 4 pings in a row have been missed, whatever triggered them. With the doubling waits that is about 15 minutes, because phones doze and a single miss is normal. Clear the state as soon as any reply or data comes from the phone.
- Every 2 hours 55 minutes without other traffic, ask for updates again, in case something was missed.

When a reply arrives after misses, tell the user the phone is back. If the connection had been down for more than 1 minute, send the take-over request again.

### 9.5 After connecting: taking over

Only one web client receives updates at a time: the one that most recently asked. After the live connection opens:

1. Wait 2 seconds, send pending acknowledgements, wait 1 more second.
2. Make a new random UUID: the **running session ID**. Send a request with action 16 and no body, whose request ID is that UUID, with field 5 of the envelope unset. This makes this client the active one; updates then arrive as replies to this request ID, with action 16.
3. Ask whether Google Messages is the default SMS app (action 31), at most once an hour. If it is not, the phone cannot send.
4. List the recent conversations (10.1). Use message kind 16 for this first listing after connecting.
5. Ping the phone (9.4).

If the take-over request's reply has unencrypted data of exactly the two bytes `72 00`, the client has been signed out: treat it as 9.7.

Updates (decrypted data of an action 16 item) have one of these fields set:

| Field | Type | Meaning |
|---|---|---|
| 2 | message | Conversations changed: {2 repeated conversation (10.2)} |
| 3 | message | Messages new or changed: {2 repeated message (11.1)} |
| 4 | message | Someone is typing: {2 {1 string conversation ID, 2 {1 int64, 2 string participant number}, 3 int32 1 started / 0 stopped}} |
| 5 | message | Settings, including the SIM cards: {2 repeated SIM card (13.1), …} |
| 6 | message | Alert: {2 enum alert kind}, below |
| 7 | message | "Is the browser there?": answer at once with action 17 and no body |
| 15 | message | The account on the phone changed: {1 string account, 2 bool enabled} |

Alert kinds:

| Number | Meaning | What to do |
|---|---|---|
| 1 | Another web client took over | Stop treating this client as active; tell the user; take over again only when the user asks, or with the optional automatic retry (9.8) |
| 2 | This client is active again | Clear that state |
| 3, 4 | Phone on mobile data, on Wi-Fi | nothing |
| 5, 6 | Phone battery low, restored | nothing |
| 7, 8 | This client was made inactive after a time-out or inactivity | as 1 |
| 9 | RCS connection news | nothing |
| 10 | Observer registered | nothing |
| 11 to 15 | The phone's database is syncing, finished, started; partial sync finished, started | may show "syncing"; after "finished", list conversations again |
| 16, 17 | Contacts refresh started, finished | nothing |
| 18 to 27 | Satellite, backup restore, push throttling | nothing |

### 9.6 Reconnecting

When the live connection ends for any reason other than the client closing it or the session being rejected:

- The first time, wait 2 seconds. After that, wait 5 seconds times (the number of failures so far plus one). Reset the count when a connection succeeds.
- On reopening, use the same header request ID (9.1). If the connection had been down for more than 1 minute, send the take-over request again (9.5).
- Report "connecting" while retrying, and "connected" once items flow.

### 9.7 Signed out, taken over, phone offline

| Situation | How the client learns it | What to do |
|---|---|---|
| Session rejected | 401/403 on the live connection or refresh; error kind 5 or 16 (2.5); three permission errors on send; 20 decryption failures in a row; `72 00` on take-over; the phone removed this device (route 14, field 5) | Stop. Delete the session. The user must sign in again (section 3) |
| Another web client took over | Alert 1, 7 or 8 | Stay connected; tell the user; take over again on request |
| Phone offline or unreachable | Missed pings (9.4); requests time out after 60 seconds | Keep the connection; tell the user; retry as in 9.4 |
| Network trouble | The live connection fails or goes silent for 1 minute | Reconnect (9.6) |
| A newer phone signed in to the account | 3.8 finds a higher phone ID | Tell the user to sign in again |

### 9.8 Disconnecting

To stop: close the live connection, stop the 5-second acknowledgement round and the pings, and fail every waiting request. The source does not send the acknowledgements still pending. **Unsure:** whether the relay then offers those items again on the next connection, counted as old (9.2). Settle by closing with items not yet acknowledged and reconnecting. Nothing needs to be sent to the relay. The phone keeps the pairing until it is unpaired (3.9).

The source has an optional, default-off mode that takes over again by itself after another client took over, waiting 5, 10 and then 30 seconds between attempts. Harness does not use it.

## 10. Conversations

### 10.1 Listing

Action 1, body:

| Field | Type | Meaning |
|---|---|---|
| 2 | int64 | How many, at most |
| 4 | enum | Folder: 1 inbox, 2 archive, 5 spam and blocked |
| 5 | message | Where to continue: {1 string last item ID, 2 int64 last item time}; unset for the first page |

Reply: {2 repeated conversation, 3 bytes (not used), 5 where to continue, or unset at the end}. Newest first.

The source lists the 25 most recent inbox conversations on every connection, and none from the archive. To go further, it asks for pages of 25 with the continuation from the previous page, waiting 30 seconds between pages. It stops at an empty page, a missing continuation, or a continuation equal to the previous one.

One conversation: action 43, body {1 string conversation ID}, reply {1 conversation}.

### 10.2 A conversation

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Conversation ID |
| 2 | string | Name as the phone shows it: the contact's name, the group's name, or a number |
| 4 | message | Latest message summary: {1 string text, 2 int64 1 if from the user, 4 string sender's name, 5 status} |
| 5 | int64 | Time of the latest message, microseconds since 1970 |
| 6 | bool | Unread |
| 10 | bool | Is a group |
| 11 | string | The user's own participant ID in this conversation; needed to send (13.1) |
| 12 | enum | State: 1 active, 2 archived, 3 deleted, 5 spam, 6 blocked, 8 in the bin |
| 13 | bool | Read-only: cannot be answered |
| 15 | string | Colour, as hex |
| 17 | string | ID of the latest message |
| 18 | enum | How to send: automatic, or forced to a given kind |
| 20 | repeated message | Participants, below |
| 21 | repeated string | Participant IDs of the others, not the user |
| 22 | enum | Kind: 1 SMS/MMS, 2 RCS |
| 26 | bool | Pinned |
| 28 | int64 | When the user marked it unread, microseconds |
| 31 | message | {1 string}: holds the conversation ID when field 1 is empty |
| 32 | message | The SIM card the conversation uses (13.1) |
| 34 | string | Group picture address |
| 35 | message | {1 string}: holds the latest message ID when field 17 is empty |

Participant:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {1 enum kind of address: 1 phone number in international form, 2 email, …; 2 string the number or address; 3 string participant ID} |
| 2 | string | First name |
| 3 | string | Full name, as saved in the phone's contacts |
| 5 | string | Colour |
| 6 | bool | Is the user |
| 7 | message | SIM payload (13.1), for the user's own entry |
| 8 | bool | Shown in the conversation |
| 10 | string | Contact ID on the phone |
| 15 | string | Number formatted for display |

**Names.** Show a person by full name; without one, by the formatted number; without that, by the raw number. A one-to-one conversation is named after the other participant. A group uses field 2 when the user named it; otherwise the client may join the participants' names. A number standing in for a name should be replaced once a real name arrives.

**Unsure:** how to tell apart a group name the user set from one the phone made up out of the members' names. Settle by comparing field 2 of named and unnamed groups.

### 10.3 Keeping up

Conversation changes arrive as updates (9.5, field 2) with whole conversation records; replace what is kept. A conversation whose state becomes 3 or 8 was deleted on the phone, and 5 or 6 was marked as spam or blocked. What to do with those is a choice for the client.

## 11. Receiving messages

### 11.1 A message

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Message ID |
| 3 | message | {1 enum}: kind details; not needed |
| 4 | message | Status: {2 enum status (11.2), 3 int64 sub-code, 4 string error text, 5 string status text such as "Read by Ana, Ben", 6 int64} |
| 5 | int64 | Time, microseconds since 1970 |
| 7 | string | Conversation ID |
| 9 | string | Sender's participant ID |
| 10 | repeated message | Parts, below |
| 11 | int64 | 1 SMS, 2 MMS downloaded, 3 MMS not yet downloaded, 4 RCS. **Unsure:** 4 is a guess; settle with an RCS chat |
| 12 | string | Temporary ID: for the user's own messages, the one given when sending (13.1) |
| 13 | message | Link preview |
| 14 | string | Subject (MMS) |
| 19 | repeated message | Reactions: {1 {1 string emoji, 2 enum kind}, 2 repeated string participant IDs} |
| 21 | message | Answer to: {1 string message ID, 2 string conversation ID} |
| 23 | message | {1 string}: holds the conversation ID when field 7 is empty |
| 24 | message | {1 string}: holds the message ID when field 1 is empty |
| 25 | message | The sender as a participant (10.2) |

A part:

| Field | Type | Meaning |
|---|---|---|
| 1 | string | Part ID, needed to ask for a full-size photo (12.6) |
| 2 | message | Text: {1 string} |
| 3 | message | A photo or file (12.1) |
| 5 | message | A location |

A message may have several parts, such as a photo and a caption. Whether it is the user's own message follows from the status: values below 100 are outgoing.

### 11.2 Message states

| Values | Meaning |
|---|---|
| 1 | Sent |
| 2 | Delivered |
| 11 | Read by the recipient |
| 3, 4, 5, 6, 7, 10, 16, 20 | Draft, waiting, sending, resending, waiting to retry, queued, scheduled, checking: still on its way |
| 8 | Failed |
| 9 | Failed: emergency number |
| 12 | Cancelled |
| 13 | Failed: too large |
| 14 | Not delivered yet |
| 15 | Being withdrawn |
| 17, 21 | Failed: recipient lost RCS or encryption |
| 18 | Failed: no retry and no fallback |
| 19, 22 | Failed: recipient could not decrypt |
| 23 | Deleted |
| 24 | Failed: negative delivery report |
| 25 to 27 | Emergency protocol, restricted, failed to encrypt |
| 100 | Received |
| 101 | Received, waiting for the user to download it on the phone |
| 102 to 105 | The phone is downloading it, or retrying |
| 106 | The phone's download failed |
| 107 | Gone from the server, or never there |
| 108, 109 | Delivered, displayed |
| 110 | Download cancelled |
| 111 | Could not fetch: file too big |
| 112 | Could not fetch: mobile data off |
| 113, 114 | Failed to decrypt, decryption stopped |
| 115 | Waiting for automatic download |
| 116 | Unknown kind of content |
| 117 | Deleted |
| 118 | Download restricted |
| 200 to 279 | Notices in the conversation, not messages: someone joined or left, the group was renamed, the chat switched between SMS and RCS, and so on |
| 300 | Deleted |

### 11.3 Older messages

Action 2, body:

| Field | Type | Meaning |
|---|---|---|
| 2 | string | Conversation ID |
| 3 | int64 | How many, at most |
| 5 | message | Where to continue: {1 string message ID, 2 int64 time **in milliseconds**}; unset for the newest page |

Reply: {2 repeated message, newest first; 4 int64 rough total in the conversation; 5 where to continue with older ones}.

To page backwards: ask without a continuation for the newest messages. Then ask again with the continuation the reply gave. If it gave none, use the oldest message received: its ID, and its time in microseconds divided by 1000. Drop messages whose time, in milliseconds, is not older than the continuation's time, since the boundary message can come again. Stop when a page adds nothing.

The source loads the 50 newest messages of a conversation when it first sees it, and up to 500 to catch up on what arrived while it was away. It marks the caught-up messages read if the conversation is not unread, or if its latest message ID (10.2 field 17) is the last one received.

### 11.4 New messages and changes

New and changed messages arrive as updates (9.5, field 3), whole records each time.

- A message ID not seen before is a new message.
- Status 200 to 279 are notices, not messages. A client may show them as small notes or drop them. The source drops the ones about a chat being created or switching between SMS and RCS, and shows the others, such as someone joining or leaving.
- Status 300 means the message was deleted on the phone: remove it. But ignore status 300 while the phone's database is syncing (alerts 11 to 15, 9.5) and while the client is listing conversations again, because the phone sends it then for messages that were not deleted.
- A known message ID is a **change** of that message. Compare the record with what was kept:
  - the status moved on (sent, delivered, read, failed; or an incoming download finished);
  - a part gained a file ID (12.5), so a photo became available;
  - the text changed (14.2);
  - the number of parts changed;
  - the conversation ID changed: the phone moved the message, as when a one-to-one chat becomes a group.
- Ignore a change that moves an incoming download status backwards (for example from "downloading" back to "waiting").
- A change whose time is very far from the kept message's time is in fact a new message that reused the ID: treat it as new. The source's threshold is 7 days later than the kept time.

Status 11 on a one-to-one message means the recipient read it. In a group, the status text "Read by …" lists names.

## 12. Photos and files

### 12.1 A file in a message

| Field | Type | Meaning |
|---|---|---|
| 1 | enum | Format, see 12.2 |
| 2 | string | File ID at the relay; empty while the phone has not uploaded it |
| 4 | string | File name |
| 5 | int64 | Size in bytes, before encryption |
| 6 | message | Picture size: {1 int64 width, 2 int64 height} |
| 7 | bytes | The content itself, for small inline data |
| 9 | string | File ID of a small preview picture |
| 11 | bytes | File key, 32 bytes (12.3) |
| 12 | bytes | Preview picture's file key |
| 14 | string | MIME type |

### 12.2 File types and limits

Formats by MIME type. When sending, look up the exact MIME type; if it is not listed, use the "other" format of its main type. When receiving, prefer field 14, and fall back to this table.

| Number | MIME type | Number | MIME type |
|---|---|---|---|
| 1 | `image/jpeg` | 20 | `audio/mp4-latm` |
| 2 | `image/jpg` | 21 | `audio/3gpp` |
| 3 | `image/png` | 22 | `audio/ogg` |
| 4 | `image/gif` | 23 | other `audio/…` |
| 5 | `image/wbmp` | 24 | `text/vcard` |
| 6 | `image/bmp`, `image/x-ms-bmp` | 25 | `application/pdf` |
| 7 | other `image/…` | 26 | `text/plain`, and other `text/…` |
| 8 | `video/mp4` | 27 | `text/html` |
| 9 | `video/3gpp2` | 28 | `application/msword` |
| 10 | `video/3gpp` | 29 | `application/vnd.openxmlformats-officedocument.wordprocessingml.document` |
| 11 | `video/webm` | 30 | `application/vnd.openxmlformats-officedocument.presentationml.presentation` |
| 12 | `video/x-matroska` | 31 | `application/vnd.ms-powerpoint` |
| 13 | other `video/…` | 32 | `application/vnd.openxmlformats-officedocument.spreadsheetml.sheet` |
| 14 | `audio/aac` | 33 | `application/vnd.ms-excel` |
| 15 | `audio/amr` | 34 | `application/vnd.android.package-archive` |
| 16 | `audio/mp3` | 35 | `application/zip` |
| 17 | `audio/mpeg` | 36 | `application/java-archive` |
| 18 | `audio/mpg` | 37 | other `application/…` |
| 19 | `audio/mp4` | 38, 39, 41 | `text/x-calendar` |
| | | 40, 42 | `text/calendar` |
| | | 0, 43 | unknown |

Limits:

- The source refuses to send files over 100 MiB.
- MMS carriers usually refuse much less, often around 1 MiB. An MMS that is too large fails with status 13. RCS takes larger files.
- The source converts some formats before sending, which a client may choose to do too: animated pictures to GIF or MP4, and voice notes to a format the phone accepts.

**Unsure:** the exact size the relay or phone accepts for RCS. Settle by sending increasing sizes.

### 12.3 How a file is encrypted in pieces

Each file has its own random 32-byte **file key**. The file is encrypted with AES-256-GCM in pieces, so it can be streamed.

Layout of the encrypted file:

| Bytes | Content |
|---|---|
| 0 | 0x00 |
| 1 | The size of one encrypted piece, as a power of two. Senders use 15, that is 32 768 bytes |
| 2 … | The pieces, one after another |

Each piece is: a random 12-byte nonce, then the ciphertext, then the 16-byte tag. A full piece therefore holds 32 768 − 28 = 32 740 bytes of the file. The last piece holds what is left, and is shorter. A file whose size is an exact multiple of 32 740 ends with a full piece; an empty file is the two header bytes alone.

Each piece's associated data is 5 bytes: first 0x01 for the last piece and 0x00 for the others, then the piece's index from 0 as an unsigned big-endian 32-bit number. This stops pieces being reordered, dropped or cut off at the end.

To decrypt: check byte 0 is 0x00. Read the piece size from byte 1, and refuse a size of 28 bytes or less, or above 4 MiB (2²²). Cut the rest into pieces of that size, the last one possibly shorter, and open each with its index and last-piece flag. The file's size is the encrypted size less 2, less 28 per piece. [Example 5](#example-5-a-file-in-pieces) shows small and full-size pieces.

A file with no file key (field 11 empty) is not encrypted. **Unsure:** whether this happens in practice. Settle by logging received files without a key.

### 12.4 Uploading

Three steps: start an upload, send the encrypted bytes, then refer to the file in a message (13.2).

**Start.** `POST https://instantmessaging-pa.googleapis.com/upload` with the common headers (2.2, with cookies and authorization) plus:

| Header | Value |
|---|---|
| `x-goog-upload-protocol` | `resumable` |
| `x-goog-upload-command` | `start` |
| `x-goog-upload-header-content-length` | the encrypted size in bytes |
| `x-goog-upload-header-content-type` | the file's MIME type |
| `content-type` | `application/x-www-form-urlencoded;charset=UTF-8` |

The body is the standard base64 text of this binary protobuf:

| Field | Type | Meaning |
|---|---|---|
| 1 | int64 | 1 |
| 2 | message | Request header (3.3) with a new request ID and the current token |
| 3 | message | The phone address |

A status other than 200 is a failure. The answer's headers give `x-goog-upload-url` (where to send the bytes), `x-goog-upload-chunk-granularity`, `x-goog-upload-control-url`, `x-goog-upload-status` and `x-guploader-uploadid`.

**Send.** `POST` to the `x-goog-upload-url` address, with the same headers except `x-goog-upload-protocol` left out, and `x-goog-upload-command: upload, finalize` and `x-goog-upload-offset: 0`. The body is all the encrypted bytes. A status other than 200 is a failure. The answer body is binary protobuf, possibly as base64 text:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {1 string file ID, 2 int64 a number} |
| 2 | string | A message |

Keep the file ID.

**Unsure:** whether large files must be sent in several steps using the chunk granularity. The source always sends everything at once. Settle by uploading a file near the limit.

### 12.5 Downloading

`GET https://instantmessaging-pa.googleapis.com/upload` with the common headers, plus `x-goog-download-metadata`. Its value is the standard base64 of this binary protobuf:

| Field | Type | Meaning |
|---|---|---|
| 1 | message | {1 string file ID, 2 bool true (encrypted)} |
| 2 | message | Request header (3.3) with a new request ID and the current token |

The body is the encrypted file. Decrypt it with the message's file key (12.3). Use the preview's ID and key to get only the preview.

### 12.6 When the file is not there yet

- **Only a preview**: a part has a preview ID but no file ID. Ask for the full file with action 36, body {1 string message ID, 2 string part ID}. The reply {1 message} is the message record again, with the file ID filled in when the phone has it.
- **No file ID yet**: the phone has not uploaded the file, often because it is still downloading the MMS (statuses 101 to 105). Wait for a change of the message (11.4). If none comes and the status says the phone has the file, ask with action 36 after a minute. Keep trying for up to 24 hours after the message's time.
- **Failed**: statuses 106, 107, 110 to 112 and 118 mean the phone could not get the file. Tell the user to open the message on the phone.

## 13. Sending texts, photos and files

### 13.1 The send request

Action 3, body:

| Field | Type | Meaning |
|---|---|---|
| 2 | string | Conversation ID |
| 3 | message | The message, below |
| 4 | message | SIM payload: {1 int32, 2 int32 SIM number}; copy it from the SIM card whose participant ID (SIM card field 7.1) equals the conversation's own participant ID (10.2 field 11). SIM cards arrive in the settings update (9.5 field 5) |
| 5 | string | Temporary ID: a new random UUID, lower-case with dashes |
| 6 | bool | Force RCS: true only for an RCS conversation set to automatic sending, when the user wants RCS |
| 8 | message | Answer to: {1 string message ID}; leave out for SMS and MMS |

The message (field 3):

| Field | Type | Meaning |
|---|---|---|
| 1 | string | The temporary ID again |
| 7 | string | Conversation ID |
| 9 | string | The user's own participant ID in the conversation (10.2 field 11) |
| 10 | repeated message | Parts: for text, one part {2 {1 string text}}; for a file, see 13.2 |
| 12 | string | The temporary ID again |

SIM card, as it arrives in settings:

| Field | Type | Meaning |
|---|---|---|
| 3 | message | {1 bool RCS enabled} |
| 5 | message | {1 SIM payload, 3 string carrier, 4 string colour, 6 string formatted number, 7 string international number} |
| 7 | message | {1 string participant ID} |

Reply: {2 message an account change, 3 enum outcome}. Outcome 1 means the phone accepted it. Outcomes 2 and 3 are temporary failures: send the same request again after 3, then 8, then 20 seconds. Outcome 4 is a failure; the source suggests Google Messages may not be the default SMS app.

**Unsure:** what outcome 4 means exactly. Settle by sending from a phone where another app is the default SMS app.

After acceptance, the phone sends the message as an update (11.4) whose field 12 is the temporary ID, with the phone's own message ID. Later updates carry its status: sending, sent, delivered, read or failed.

- If no update with the temporary ID arrives within 1 minute, tell the user the phone has not confirmed the message.
- If no reply to the request comes within 3 minutes, tell the user the phone is not responding.

### 13.2 Sending a photo or file

1. Read the file and find its MIME type. Without one, detect it from the content.
2. Refuse files over 100 MiB.
3. Make a random 32-byte file key, and encrypt the file in pieces (12.3).
4. Upload it (12.4) and keep the file ID.
5. Send action 3 as in 13.1 with one part {3 file}, where the file (12.1) has: format (12.2), file ID, file name, size **before** encryption, file key, and MIME type.
6. A caption goes in a second part {2 {1 string caption}} after the file part.

The phone downloads the file from the relay, decrypts it and sends it on as MMS or RCS.

## 14. Read state, edits, deletions, failures, reactions

### 14.1 Marking as read

Action 10, body {2 string conversation ID, 3 string ID of the newest message read}. No reply is awaited; drop the waiting entry after 60 seconds. The phone marks everything up to that message read.

Reading on the phone shows up as a conversation update (9.5 field 2) whose unread flag (10.2 field 6) is false. Then everything up to its latest message (field 17, at the time in field 5) counts as read. A conversation marked unread by the user has field 28 at or after its latest message's time.

### 14.2 Edits: Google Messages has no editing

There is no action for editing a sent message. Nothing in the protocol lets the client edit.

A received message's text can still change. Some RCS senders can edit, and an MMS text may be filled in later. It shows up as a change of the message (11.4) with different text in the same part. The client can show it as an edit. Harness's existing program does so.

### 14.3 Deletions: only on the phone

Action 23, body {2 string message ID}, reply {2 bool success}. This deletes the message **only on the paired phone**, and so from this client's view. It does not withdraw it from the recipient. There is no "delete for everyone".

A message deleted on the phone arrives as a change with status 300 (see 11.4 for when to ignore it); 23 and 117 are also deleted states.

### 14.4 Reactions

Action 38, body {1 string message ID, 2 {1 string emoji, 2 enum kind}, 3 enum 1 add / 2 remove / 3 replace, 4 SIM payload}, reply {1 bool success}. Received reactions are in field 19 of the message, updated by changes. Reactions mostly work in RCS chats; to SMS recipients the phone may send a text describing the reaction.

Emoji kinds: 1 👍, 2 😍, 3 😂, 4 😮, 5 😥, 6 😠, 7 👎, 9 🤔, 10 😢, 11 😡, 12 ❤️ (with U+FE0F), and 8 for any other emoji. Always put the emoji itself in field 2.1, with the kind matching it, or 8.

### 14.5 Typing

Action 12, body {2 {1 string conversation ID, 3 bool typing}, 3 SIM payload}. It is only useful in RCS chats. Received typing arrives as an update (9.5 field 4).
### 14.6 Failed messages

An outgoing message fails when its status becomes one of the failure values in 11.2 (8, 9, 12, 13, 17, 18, 19, 21, 22, 24 to 27). The error text in status field 4, and the sub-code in field 3, may say more. The client should mark the message as not sent and say why: too large, recipient no longer on RCS, not an emergency-capable number, or a general failure.

To try again, send action 25 with {2 string message ID}. The phone resends it.

### 14.7 What Google Messages does not have

- No editing of sent messages (14.2).
- No deleting for everyone; deleting only removes the message from the phone (14.3).
- No reliable read receipts for SMS; only RCS reports "read".
- No way for the client to send without the phone: the phone must be on and online.

## 15. Worked examples

These inputs are made up. The outputs were calculated with a standard cryptography library (Python's `cryptography` package) and checked: each encryption was decrypted again, and the signature verified. Hex is lower case. Private keys are given as 32-byte big-endian numbers.

### Example 1: key agreement and the emoji

Inputs:

| Item | Hex |
|---|---|
| Client pairing private key | `0a0c55a327d3fde0be001fe0620ef5717a25454aa33579dc0e4578bd8004c875` |
| Client public x | `c1a8bcdb5749a978c2b1a60cfe36ed6be35dc0ba2d4a8d82d95a62c9d38bde41` |
| Client public y | `ce5d1a8a2ddc7f09e65b9b40b5f224167c898fc7e69b18e5c5edd5628f3af742` |
| Phone pairing private key (only to check) | `12c77dc4a8dc1c78fd5019d8c53e0ebaaff5c5d0a0eab8f503072eeedf3b2fc3` |
| Phone public x | `39dcf20711d5e22228a86cc1ae20590483f82a827e304451e5ce3e9f6969eba6` |
| Phone public y | `4a129e92e3f821b26baf52948070f1927871ecb5cdc5fcf089ad2b3bc1805173` |
| Client's random (opening) | `101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f` |
| Phone's random | `303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f` |

The closing message (3.5 step 2), 80 bytes:

`0804124c0a4a080112460a2100c1a8bcdb5749a978c2b1a60cfe36ed6be35dc0ba2d4a8d82d95a62c9d38bde41122100ce5d1a8a2ddc7f09e65b9b40b5f224167c898fc7e69b18e5c5edd5628f3af742`

Its SHA-512, the commitment:

`28ccead7069bbd78755a72facec623a0de91f230512bbaeb5d1ea6c6c5fc00f2fe27c3bd04c5a4c6ac94b5099ebd309049fb992b2f62f1fb4ddc16d76a04dae9`

The opening message (3.5 step 3), 134 bytes:

`080212830108011220101112131415161718191a1b1c1d1e1f202122232425262728292a2b2c2d2e2f1a440864124028ccead7069bbd78755a72facec623a0de91f230512bbaeb5d1ea6c6c5fc00f2fe27c3bd04c5a4c6ac94b5099ebd309049fb992b2f62f1fb4ddc16d76a04dae922174145535f3235365f4342432d484d41435f534841323536`

The phone's UKEY2 message as it would arrive in 3.6 field 5, 116 bytes:

`0803127208011220303132333435363738393a3b3c3d3e3f404142434445464748494a4b4c4d4e4f1864224a080112460a210039dcf20711d5e22228a86cc1ae20590483f82a827e304451e5ce3e9f6969eba61221004a129e92e3f821b26baf52948070f1927871ecb5cdc5fcf089ad2b3bc1805173`

Results:

| Step | Hex |
|---|---|
| Raw ECDH result | `dcdc999f18d073bf81cb0c88d400a1a3f8604cf87e104b5b7072cc8606d615f9` |
| Shared secret (SHA-256 of it) | `7a693d0b1a90ade17c8d5d59a11d5dc7ec188043fc459e2a9caffd115a85fbba` |
| Authentication value | `96db1db367562d59db9f8d4dfbce5bd95cdc9b82b9681f38250b35d1ae23281a` |
| Next-step value | `9ea9e7e157555a1e2f8cafe1c61450f8124395958cbba4632bedea817a1fb623` |

The emoji: the first four bytes `96db1db3` are 2 530 942 387. With list version 0, 2 530 942 387 mod 305 = 232, which is 🧦. With list version 1, 2 530 942 387 mod 308 = 127, which is 🧀.

### Example 2: request keys

Continuing from example 1, with the fixed salt of 7.3:

| Step | Value |
|---|---|
| Client part | `791df632103b19477c855d055db9114b6a77bc2a8abbbf93caf84fabd75fbff8` |
| Server part | `07e28dd56bb2aa57ede5f84faa07a68b8db37ff133dd9582de0cb65763f893f7` |
| Version 0: AES key, HMAC key | the client part, the server part |
| Client part's score | 499 328 236 |
| Server part's score | 136 986 400 |
| Version 1: order | server part first, as its score is lower |
| Version 1: mixed value | `a8c811d8a22401206b058c1d6f9f91ec067bf9109715c18db313d9c7fa0b0271` |
| Version 1: AES key | `70b7f011f907b55b6fb3b8a4fb36e1fe399d18220d1f554790567519e23cec4c` |
| Version 1: HMAC key | `a44fae4d95c505086f34e52ab9ba203f09d404c583e53b2f2b23349a134ffbf0` |

### Example 3: encrypting a request

With the version 1 keys of example 2, this "mark read" body (14.1: conversation `57`, message `1093`) as binary protobuf:

`120235371a0431303933`

and the counter block `000102030405060708090a0b0c0d0e0f` (a real client picks it at random):

| Part | Hex |
|---|---|
| Ciphertext | `da682ea0e78518699b22` |
| HMAC over ciphertext and counter block | `97f9416edca930dea347138204395a167416e2b15d71b7b617b80a77e845c571` |
| Whole result, 58 bytes | `da682ea0e78518699b22000102030405060708090a0b0c0d0e0f97f9416edca930dea347138204395a167416e2b15d71b7b617b80a77e845c571` |

### Example 4: signing a token refresh

Refresh key:

| Item | Value |
|---|---|
| Private key | `59927f97792ef0a0ca5773e41cd62c90f0d3517c5cfa30f887362c97d03769a5` |
| As JSON Web Key `d` | `WZJ_l3ku8KDKV3PkHNYskPDTUXxc-jD4hzYsl9A3aaU` |
| `x` | `e0yGxVukQrCz3p7TVdC0L09vb7WYtaOmzxMtdKHqKIk` |
| `y` | `w5sx5qsrwhw17ryxsaAtyvw7vrCrBEDrFkSdizF6kGE` |
| Public half as SubjectPublicKeyInfo DER, 91 bytes, as sent in sign-in field 2.36.3 | `3059301306072a8648ce3d020106082a8648ce3d030107034200047b4c86c55ba442b0b3de9ed355d0b42f4f6f6fb598b5a3a6cf132d74a1ea2889c39b31e6ab2bc21c35eebcb1b1a02dcafc3bbeb0ab0440eb16449d8b317a9061` |

Request ID `3f1e8a52-6c0d-4b7e-9a14-2d5c8e7f0b61`, time field 1767268800123000 (2026-01-01 12:00:00.123 UTC in milliseconds, times 1000).

| Step | Value |
|---|---|
| Text signed | `3f1e8a52-6c0d-4b7e-9a14-2d5c8e7f0b61:1767268800123000` |
| Its SHA-256 | `f9fe780788f0a2bd0fae4a6c77a17f87adc123a06241105242ef9f5f9afd80ca` |
| One valid signature, DER, 72 bytes | `3046022100e4ddaea547f63a596282e74d5786c5517512e18ccd43198a7560aea7a71bd8c5022100bb98b53a7c96aba03c77c8a64d29e0042f435bc4022832284212c8620ea00c76` |

ECDSA signatures use a random number, so a correct implementation will make a different signature each time. Test by checking that this signature verifies with the public key, and that your own signatures verify too.

### Example 5: a file in pieces

**Small pieces**, to see every byte. A sender always uses piece size 15, but a reader must follow byte 1, so this file uses 6 (64-byte pieces, 36 bytes of file each). File key `404142434445464748494a4b4c4d4e4f505152535455565758595a5b5c5d5e5f`.

The file, 79 bytes, is the ASCII text "Made-up file for Harness tests: three pieces of thirty-six bytes at most, done.":

`4d6164652d75702066696c6520666f72204861726e6573732074657374733a20746872656520706965636573206f66207468697274792d736978206279746573206174206d6f73742c20646f6e652e`

The encrypted file is 165 bytes: header `0006`, then three pieces:

| Piece | Associated data | Nonce | Ciphertext | Tag |
|---|---|---|---|---|
| 0 | `0000000000` | `a0a0a0a0a0a0a0a0a0a0a0a0` | `5ddceb6c622275f8aea33b82024cb0636567474f85d5111f61e312fd1cb0863753ff37e8` | `1dc76bdf1145387da6a00513b2268dd2` |
| 1 | `0000000001` | `a1a1a1a1a1a1a1a1a1a1a1a1` | `bdda5bfdf652fa9eac6ac6540f2527a6f96d072c6b09820fbc196639836d6df6ded3a2a6` | `18fdee5e671ee21bea3f6eb91ac019a3` |
| 2 (last) | `0100000002` | `a2a2a2a2a2a2a2a2a2a2a2a2` | `ce3e567a4c1def` | `df2cfca04467c05b76052f6cc6849240` |

Pieces 0 and 1 are 64 bytes each; piece 2 is 35 bytes (12 + 7 + 16).

**Full-size pieces.** Same key. The file is 70 000 bytes where byte *i* has the value *i* mod 251. Its SHA-256 is `9dc177c2fde29dea8e7c29f7ddf147b7c449c99d049c62f3aac0a5933ecf76a3`. Piece *k* uses a nonce of twelve bytes all equal to 0xb0 + *k*.

| Piece | Encrypted length | File bytes | First 16 ciphertext bytes | Tag |
|---|---|---|---|---|
| 0 | 32 768 | 32 740 | `5ff876a2f0e687d39329f75454ea8239` | `269e0a5b61c5aacfe2fe9e3b1c20160d` |
| 1 | 32 768 | 32 740 | `c5db010d0ec602f4acb0bdbd90291ba3` | `411df7a8ef243c6643d6c40a13ea248a` |
| 2 (last) | 4 548 | 4 520 | `5a3143b6e3fcd2b2155545fc89c37d60` | `2c2e961044a134f727e7469f16a0b72f` |

The whole encrypted file is 70 086 bytes (header `000f`, then the pieces). Its SHA-256 is `7545e6402a4ce8e81b0e4717cbce94cfacf39dd706d06c177bba589e42809119`.

### Example 6: the JSON array form

An acknowledgement (9.3) with request ID `0b6f2d3e-1c4a-4e8b-9f70-5a2c3d4e5f60`, token bytes `01020304`, web app version as in 3.3, one delivery ID `abc`, and a browser address {user number 7, source ID `s1`, network `GDitto`}:

`[["0b6f2d3e-1c4a-4e8b-9f70-5a2c3d4e5f60",null,"GDitto",null,null,"AQIDBA==",[null,null,2026,9,2,null,4,null,6]],[],null,[["abc",[7,"s1","GDitto"]]]]`

The request header has 7 slots (highest field 7) and the web app version 9 slots (highest field 9). The acknowledgement itself has 4 slots; slot 2 is the empty message `[]`, and slot 3 is unused.

### Example 7: the authorization header

A made-up `SAPISID` value `ExampleOnlyNotARealValue/AbC-dEf_123` at time 1767268800:

| Step | Value |
|---|---|
| Text hashed | `1767268800 ExampleOnlyNotARealValue/AbC-dEf_123 https://messages.google.com` |
| Header | `SAPISIDHASH 1767268800_d73111471a6e74127b9f8f70e15d60ba6e3ff2db` |

### Example 8: the device name sent at sign-in

With the session ID `6f0b2c4e-8d1a-4f3b-9c7e-a5d2e1f08b34`, sign-in field 2.1.2 is `messages-web-6f0b2c4e8d1a4f3b9c7ea5d2e1f08b34`.

## Points left unsure

Each is also marked where it comes up.

1. Whether the browser version in the headers must stay close to current Chrome (2.2).
2. Whether shorter JSON arrays without trailing `null`s are accepted (2.4).
3. What the web app version fields 7 and 9 mean (3.3).
4. Which phone to try when the first one does not answer and the account has several (3.4).
5. Whether the phone ID is a registration time in milliseconds (3.4).
6. How long the phone waits for the emoji tap (section 4).
7. How long a bot check answer stays valid (section 5).
8. How to tell a group name the user set from one the phone made up (10.2).
9. Whether message kind 4 in message field 11 is RCS (11.1).
10. The largest file RCS accepts (12.2).
11. Whether received files can lack a file key (12.3).
12. Whether large uploads must be split (12.4).
13. What send outcome 4 means exactly (13.1).
14. Whether the relay offers items again that were not acknowledged before closing (9.8).

### What the copy check found about them

The copy check of the Rust client looked at two open-source clients: mautrix-gmessages at commit `9c9295b` (22 December 2026), the version this file describes, and nix-gmsg-tui at commit `49f480d` (17 November 2026).

- **Point 1:** a fixed, older browser version has kept working for long stretches. mautrix-gmessages sent Chrome 123 from February 2024 to November 2025, then 141, 146 from March 2026 and 152 from September 2026. The titles of those changes call them updates of version numbers or protocol definitions; none mentions a refused sign-in. So Google has accepted a browser version well over a year old.
- **Points 2 to 14:** neither client settles them. Both leave them open or make a choice without a reason from Google. They still need a real phone and Google account, as each point says.

## Appendix: emoji lists

Index *n* is found in the row starting at the tens below *n*, in column +(*n* mod 10).

### List for version 0 (305 entries)

| Index | +0 | +1 | +2 | +3 | +4 | +5 | +6 | +7 | +8 | +9 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 😁 | 😅 | 🤣 | 🫠 | 🥰 | 😇 | 🤩 | 😘 | 😜 | 🤗 |
| 10 | 🤔 | 🤐 | 😴 | 🥶 | 🤯 | 🤠 | 🥳 | 🥸 | 😎 | 🤓 |
| 20 | 🧐 | 🥹 | 😭 | 😱 | 😖 | 🥱 | 😮‍💨 | 🤡 | 💩 | 👻 |
| 30 | 👽 | 🤖 | 😻 | 💌 | 💘 | 💕 | ❤ | 💢 | 💥 | 💫 |
| 40 | 💬 | 🗯 | 💤 | 👋 | 🙌 | 🙏 | ✍ | 🦶 | 👂 | 🧠 |
| 50 | 🦴 | 👀 | 🧑 | 🧚 | 🧍 | 👣 | 🐵 | 🐶 | 🐺 | 🦊 |
| 60 | 🦁 | 🐯 | 🦓 | 🦄 | 🐑 | 🐮 | 🐷 | 🐿 | 🐰 | 🦇 |
| 70 | 🐻 | 🐨 | 🐼 | 🦥 | 🐾 | 🐔 | 🐥 | 🐦 | 🕊 | 🦆 |
| 80 | 🦉 | 🪶 | 🦩 | 🐸 | 🐢 | 🦎 | 🐍 | 🐳 | 🐬 | 🦭 |
| 90 | 🐠 | 🐡 | 🦈 | 🪸 | 🐌 | 🦋 | 🐛 | 🐝 | 🐞 | 🪱 |
| 100 | 💐 | 🌸 | 🌹 | 🌻 | 🌱 | 🌲 | 🌴 | 🌵 | 🌾 | ☘ |
| 110 | 🍁 | 🍂 | 🍄 | 🪺 | 🍇 | 🍈 | 🍉 | 🍋 | 🍌 | 🍍 |
| 120 | 🍎 | 🍐 | 🍒 | 🍓 | 🥝 | 🥥 | 🥑 | 🥕 | 🌽 | 🌶 |
| 130 | 🫑 | 🥦 | 🥜 | 🍞 | 🥐 | 🥨 | 🧀 | 🍗 | 🍔 | 🍟 |
| 140 | 🍕 | 🌭 | 🌮 | 🥗 | 🥣 | 🍿 | 🦀 | 🦑 | 🍦 | 🍩 |
| 150 | 🍪 | 🍫 | 🍰 | 🍬 | 🍭 | ☕ | 🫖 | 🍹 | 🥤 | 🧊 |
| 160 | 🥢 | 🍽 | 🥄 | 🧭 | 🏔 | 🌋 | 🏕 | 🏖 | 🪵 | 🏗 |
| 170 | 🏡 | 🏰 | 🛝 | 🚂 | 🛵 | 🛴 | 🛼 | 🚥 | ⚓ | 🛟 |
| 180 | ⛵ | ✈ | 🚀 | 🛸 | 🧳 | ⏰ | 🌙 | 🌡 | 🌞 | 🪐 |
| 190 | 🌠 | 🌧 | 🌀 | 🌈 | ☂ | ⚡ | ❄ | ⛄ | 🔥 | 🎇 |
| 200 | 🧨 | ✨ | 🎈 | 🎉 | 🎁 | 🏆 | 🏅 | ⚽ | ⚾ | 🏀 |
| 210 | 🏐 | 🏈 | 🎾 | 🎳 | 🏓 | 🥊 | ⛳ | ⛸ | 🎯 | 🪁 |
| 220 | 🔮 | 🎮 | 🧩 | 🧸 | 🪩 | 🖼 | 🎨 | 🧵 | 🧶 | 🦺 |
| 230 | 🧣 | 🧤 | 🧦 | 🎒 | 🩴 | 👟 | 👑 | 👒 | 🎩 | 🧢 |
| 240 | 💎 | 🔔 | 🎤 | 📻 | 🎷 | 🪗 | 🎸 | 🎺 | 🎻 | 🥁 |
| 250 | 📺 | 🔋 | 💻 | 💿 | ☎ | 🕯 | 💡 | 📖 | 📚 | 📬 |
| 260 | ✏ | ✒ | 🖌 | 🖍 | 📝 | 💼 | 📋 | 📌 | 📎 | 🔑 |
| 270 | 🔧 | 🧲 | 🪜 | 🧬 | 🔭 | 🩹 | 🩺 | 🪞 | 🛋 | 🪑 |
| 280 | 🛁 | 🧹 | 🧺 | 🔱 | 🏁 | 🐪 | 🐘 | 🦃 | 🍞 | 🍜 |
| 290 | 🍠 | 🚘 | 🤿 | 🃏 | 👕 | 📸 | 🏷 | ✂ | 🧪 | 🚪 |
| 300 | 🧴 | 🧻 | 🪣 | 🧽 | 🚸 |  |  |  |  |  |

### List for version 1 (308 entries)

| Index | +0 | +1 | +2 | +3 | +4 | +5 | +6 | +7 | +8 | +9 |
|---|---|---|---|---|---|---|---|---|---|---|
| 0 | 😅 | 🤣 | 🫠 | 😘 | 😜 | 🤔 | 🤐 | 😴 | 🥶 | 🤯 |
| 10 | 🤠 | 🥳 | 🥸 | 🧐 | 🥹 | 😭 | 😱 | 😖 | 🥱 | 😮‍💨 |
| 20 | 🤡 | 💩 | 👻 | 👽 | 🤖 | 😻 | 💌 | 💘 | 💕 | ❤ |
| 30 | 💢 | 💥 | 💫 | 🗯 | 💤 | 🙌 | 🙏 | ✍ | 🦶 | 👂 |
| 40 | 🧠 | 🦴 | 👀 | 🧑 | 🧚 | 🧍 | 👣 | 🐵 | 🐶 | 🐺 |
| 50 | 🦊 | 🦁 | 🐯 | 🦓 | 🦄 | 🐑 | 🐮 | 🐷 | 🐿 | 🐰 |
| 60 | 🦇 | 🐻 | 🐨 | 🐼 | 🦥 | 🐾 | 🐔 | 🐥 | 🐦 | 🕊 |
| 70 | 🦆 | 🦉 | 🪶 | 🦩 | 🐸 | 🐢 | 🦎 | 🐍 | 🐳 | 🐬 |
| 80 | 🦭 | 🐠 | 🐡 | 🦈 | 🪸 | 🐌 | 🦋 | 🐛 | 🐝 | 🐞 |
| 90 | 🪱 | 💐 | 🌸 | 🌹 | 🌻 | 🌱 | 🌲 | 🌴 | 🌵 | 🌾 |
| 100 | ☘ | 🍁 | 🍂 | 🍄 | 🪺 | 🍇 | 🍈 | 🍉 | 🍋 | 🍌 |
| 110 | 🍍 | 🍎 | 🍐 | 🍒 | 🍓 | 🥝 | 🥥 | 🥑 | 🥕 | 🌽 |
| 120 | 🌶 | 🫑 | 🥦 | 🥜 | 🍞 | 🥐 | 🥨 | 🧀 | 🍗 | 🍔 |
| 130 | 🍟 | 🍕 | 🌭 | 🌮 | 🥗 | 🥣 | 🍿 | 🦀 | 🦑 | 🍦 |
| 140 | 🍩 | 🍪 | 🍫 | 🍰 | 🍬 | 🍭 | ☕ | 🫖 | 🍹 | 🥤 |
| 150 | 🧊 | 🥢 | 🍽 | 🥄 | 🧭 | 🏔 | 🌋 | 🏕 | 🏖 | 🪵 |
| 160 | 🏗 | 🏡 | 🏰 | 🛝 | 🚂 | 🛵 | 🛴 | 🛼 | 🚥 | ⚓ |
| 170 | 🛟 | ⛵ | ✈ | 🚀 | 🛸 | 🧳 | ⏰ | 🌙 | 🌡 | 🌞 |
| 180 | 🪐 | 🌠 | 🌧 | 🌀 | 🌈 | ☂ | ⚡ | ❄ | ⛄ | 🔥 |
| 190 | 🎇 | 🧨 | ✨ | 🎈 | 🎉 | 🎁 | 🏆 | 🏅 | ⚽ | ⚾ |
| 200 | 🏀 | 🏐 | 🏈 | 🎾 | 🎳 | 🏓 | 🥊 | ⛳ | ⛸ | 🎯 |
| 210 | 🪁 | 🔮 | 🎮 | 🧩 | 🧸 | 🪩 | 🖼 | 🎨 | 🧵 | 🧶 |
| 220 | 🦺 | 🧣 | 🧤 | 🧦 | 🎒 | 🩴 | 👟 | 👑 | 👒 | 🎩 |
| 230 | 🧢 | 💎 | 🔔 | 🎤 | 📻 | 🎷 | 🪗 | 🎸 | 🎺 | 🎻 |
| 240 | 🥁 | 📺 | 🔋 | 💿 | ☎ | 🕯 | 💡 | 📖 | 📚 | 📬 |
| 250 | ✏ | ✒ | 🖌 | 🖍 | 📝 | 💼 | 📋 | 📌 | 📎 | 🔑 |
| 260 | 🔧 | 🧲 | 🪜 | 🧬 | 🔭 | 🩹 | 🩺 | 🪞 | 🛋 | 🪑 |
| 270 | 🛁 | 🧹 | 🧺 | 🔱 | 🏁 | 🐪 | 🐘 | 🦃 | 🍜 | 🍠 |
| 280 | 🚘 | 🤿 | 🃏 | 👕 | 📸 | 🏷 | ✂ | 🧪 | 🚪 | 🧴 |
| 290 | 🧻 | 🪣 | 🧽 | 🚸 | 🍋‍🟩 | 🐦‍🔥 | 🐲 | 🪅 | 🦜 | 🏺 |
| 300 | 🗿 | 🫐 | ⛽ | 🍱 | 🥡 | 🧋 | 🍼 | 📐 |  |  |

Entries made of more than one code point, exactly as they must be compared and shown:

| Entry | Code points |
|---|---|
| 🍋‍🟩 | U+1F34B U+200D U+1F7E9 |
| 🐦‍🔥 | U+1F426 U+200D U+1F525 |
| 😮‍💨 | U+1F62E U+200D U+1F4A8 |
