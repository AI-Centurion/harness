# How Harness talks to its Google Messages helper

Harness links a Google Messages account through a helper program, started and read by `src-tauri/src/inbox/helper.rs`, with the sign-in window in `src-tauri/src/inbox/sign_in_window.rs` and `google_messages.rs`, and the saved messages in `store.rs`. The helper is now the Rust program in this folder, the Cargo package `harness-google-messages`, written from `PROTOCOL.md`. It replaced the Go program in `message-bridges/`, whose Google Messages part has since been removed; that folder now runs Instagram only. This file describes the exchange as Harness and the Rust program do it. "The Go program" below is the former Google Messages helper: what it did is kept where the two differ, to explain the disagreements.

The JSON field names below are exact. Where the two sides disagree, a **Disagreement:** note says how, and a **Settled:** note says what the Rust program does about it.

## 1. Start-up

### How Harness starts the helper

- Only while messaging is turned on in Harness, and only when the helper is not already running.
- In a development build, Harness first builds the helper from this checkout (`src-tauri/src/inbox/helper_build.rs`). For Google Messages it runs `cargo build -p harness-google-messages`, as it does for the WhatsApp helper, and starts the program from Cargo's target folder. It deletes the Go program's `<folder>/helper`, which the Go build wrote there. A release build refuses to start it ("works only in a development build so far").
- The **folder** is `google_messages` inside Harness's data directory. Harness creates it if missing.
- Arguments: `google_messages`, then the folder's full path, then `link` when no account is linked. An account counts as linked when Harness's setting `google_messages_linked` is `true`.
- Standard input and output are pipes. Standard error goes to `<folder>/helper.log`, which Harness empties at each start.
- Environment: Harness's own, unchanged. The Go program read none.

### What the Go program did at start

- Fewer than two arguments after the program name: it printed a usage line to standard error and exited with code 2.
- It set its file creation mask so that new files and folders were readable by the user only (mode 0600 and 0700).
- With `link`, it first deleted the old session: `session.db`, `session.db-wal`, `session.db-shm` and the `media` folder.
- It created `<folder>/media` (mode 0700).
- It wrote its log to standard error at warning level and above, one JSON object per line.
- If anything failed before it was ready (unknown service name, session store unreadable), it printed the error to standard error, wrote a `state` event with `state` `disconnected` and the error, and exited with code 1.
- Then it read commands from standard input.

A linked account connects by itself at start; Harness sends no command for that. Without `link` and without a saved session, the Go program waited for `sign_in`.

### What the Rust program does at start

- Arguments other than `google_messages <folder>` or `google_messages <folder> link`: it prints a usage line to standard error and exits with code 2.
- It creates the folder, readable by the user only (0700), and makes every file it writes there readable by the user only (0600).
- It deletes what the Go program left: `session.db`, `session.db-wal`, `session.db-shm`, `session.db-journal` and the `media` folder. It cannot read them.
- With `link`, it also deletes its own session, `google-messages-session.json`, and the `files` folder, then waits for `sign_in`.
- Without `link`, it loads its session. If the Go program's session was there, or there is no session, it sends `state` `unlinked` with "Harness connects to Google Messages in a new way. Sign in again." and exits with code 0, so Harness asks the user to sign in. If the session cannot be read, it deletes it and does the same with "The saved Google Messages session could not be read. Sign in again."
- With a session, it connects by itself (`PROTOCOL.md` section 9).
- It writes its log to standard error, warnings and errors only, one plain line each, never with tokens, keys, cookies or message text.
- If it cannot create the folder, it writes `state` `disconnected` with the error and exits with code 1.

### Restarts

When the helper ends while an account is linked, Harness shows `disconnected` with the helper's last error, or "The Google Messages helper stopped; starting it again.", and starts it again after 5 seconds. When it ends with no account linked, Harness shows `unlinked` with the last error and does not restart it. Harness does not look at the exit code.

## 2. Lines and ordering

- Each command is one line of JSON on the helper's standard input. Each event is one line of JSON on its standard output. Both use UTF-8 and end with a newline.
- A command line may be up to 32 MiB. The Go program reported a line that was not valid JSON as `unreadable command` on standard error and sent no answer. The Rust program answers such a line with `error` `unreadable command: …` when it can find its `request` number, and otherwise logs it the same way; neither quotes the line.
- Each command gets exactly one `answer` event with the same `request` number. Commands may be handled at the same time as each other, as the Go program did, so answers can come in any order.
- Harness waits up to 100 seconds for an answer, then gives up with "Google Messages did not answer." A late answer is ignored.
- Harness ignores event lines it cannot parse (it logs them) and events of unknown `type`.

**While linking** (started with `link`), events about the account are held back until the `linked` event, then sent right after it in their original order. Harness deletes the last account's saved messages when `linked` arrives, so nothing of the new account may come before it. This includes `state` events with `connecting`, `connected` and `disconnected`. Only `state` events about the sign-in itself (`linking`, and `unlinked` on failure) and answers are not held back. Started without `link`, the Go program held nothing back.

## 3. Commands

Every command has these fields:

| Field | Type | Required | Meaning |
|---|---|---|---|
| `request` | integer | yes | Harness numbers commands 1, 2, 3, … from each start of Harness |
| `type` | string | yes | `sign_in`, `sign_in_check`, `send`, `send_file`, `read`, `download` or `unlink` |

An unknown `type` is answered with `error` `unknown command "<type>"`.

### `sign_in`

Sent once the user has signed in to Google in Harness's sign-in window.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `cookies` | object of string to string | yes | Cookie name to value: `SID`, `HSID`, `SSID`, `APISID`, `SAPISID`, `OSID`, and `__Secure-1PSIDTS` when the account has it (`PROTOCOL.md` 2.3) |

Answer:

| Field | Type | When |
|---|---|---|
| `script` | string | Google wants the bot check: JavaScript for Harness to run on the sign-in page (section 6) |
| `error` | string | Sign-in could not start: bad cookies, no phone on the account, the phone did not answer, an account that cannot pair this way |

An answer with neither means the emoji step has started. `state` events with `linking` and an `emoji` follow (section 4).

### `sign_in_check`

Sent after running the bot check script.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `result` | string | yes | The text the script produced (section 6) |

Answer: like `sign_in`.

**Disagreement:** the Go program could answer `sign_in_check` with another `script`. Harness ignores any `script` in this answer and closes the sign-in window, so a second check would leave the sign-in waiting until the helper is stopped.

**Settled:** when Google asks for the check again, the Rust program answers `sign_in_check` with `error` "Google's check blocked the sign-in. Use Google Messages on the phone for a while, then try again." and never a second `script`.

### `send`

| Field | Type | Required | Meaning |
|---|---|---|---|
| `conversation` | string | yes | The conversation's address (section 5) |
| `text` | string | yes | The text to send |

The helper waits until the phone accepts the message or fails it, at most 30 seconds. Then:

- On failure within that time: answer with `error`, a reason for the user.
- Otherwise (accepted, or 30 seconds passed): an `update` event with the sent message, then an empty answer. In the Go program the message had a new random `id` starting with `$`, `sender` `@user:harness.invalid`, `from_me` true, `read` true, `kind` `text`, the text, and `sent_at` the time the command arrived.
- A failure after that point arrives later as an `edit` of that message whose `text` is the original text followed by a blank line and `Not sent: <reason>`.

The Rust program's message, when the phone confirms it in time, is the phone's own record of it: its `id` is the phone's message ID, `sender` is `user`, and `sent_at` is the phone's time. When 30 seconds pass first, the message has a random `id` and the time the command arrived, and later changes to it arrive as edits of that `id`.

### `send_file`

New with the Rust program. `Helper::send_file` in `helper.rs` sends it when the user attaches a photo or file to a reply in a text chat and presses Send, one command for each file, with an empty `text` and the attached file's own name as `file_name`. The `file` is a copy Harness made in its `outgoing-files/` folder (`inbox/outgoing_files.rs`), named by an id, so `file_name` is always given. Harness waits for the answer with no time limit, until the helper answers or stops: a large upload can take longer than the 100 seconds of other commands, and one reported as failed while still going on would be sent twice when tried again.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `conversation` | string | yes | The conversation's address |
| `file` | string | yes | The full path of the file on this Mac. The helper reads it itself, so the file does not pass through the 32 MiB command line |
| `text` | string | no | A caption, sent in the same message; empty for none |
| `file_name` | string | no | The name the recipient sees; the file's own name when empty |
| `mime` | string | no | The file's MIME type; found from its name or content when empty |

The helper encrypts the file, uploads it (`PROTOCOL.md` 12.2 to 12.4) and sends it as one message, with the caption as its text. Files over 100 MiB and paths that are not full are answered with `error`. Then as for `send`: an `update` with the message, of the file's `kind`, with `file_name`, `mime` and `service_data`, then the answer.

### `read`

Sent when the user opens a conversation with unread messages.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `conversation` | string | yes | The conversation's address |
| `messages` | array of objects | yes | The messages that were unread, each {`id` string, `service_data` string} |

The Go program took the `id` of the **last** element and marked the conversation read up to that message on the phone. An empty list does nothing. Answer: empty.

**Disagreement:** Harness lists the unread messages in no set order (its query has no ordering), so the last element is not always the newest. The Go program also ignored `service_data`. A replacement should mark read up to the newest of the listed messages.

**Settled:** the Rust program marks read up to the newest of the listed messages, by the times it keeps for the messages it has seen since it started. If it has seen none of them, it takes the last listed one, as the Go program does. It ignores `service_data` too.

### `download`

Sent when the user opens a photo or file.

| Field | Type | Required | Meaning |
|---|---|---|---|
| `conversation` | string | yes | The conversation's address |
| `message_id` | string | yes | The message's `id` |
| `service_data` | string | yes | The message's `service_data` (section 5) |

Answer: `file`, the full path of the file on disk, or `error`. Harness then copies or opens the file under the message's `file_name` and `mime`.

**Disagreement:** the Go program used only `service_data` and ignored `conversation` and `message_id`. It could do so because it had already saved every received file in `media/` when the message arrived, so the answer was immediate. A replacement that downloads only on request has the `message_id` and `conversation` it needs, but must answer within Harness's 100 seconds.

**Settled:** the Rust program downloads a file only when asked, decrypts it and keeps it in `files/`, under a name made from `conversation` and `message_id`. A second `download` of the same message gives the kept file at once.

### `unlink`

Sent when the user removes the account. Harness first sets `google_messages_linked` to `false`, so that the helper is not started again.

No other fields. The Rust program does the same, deleting `google-messages-session.json` and `files/`. The Go program signed out (which unpairs this device on the phone, `PROTOCOL.md` 3.9), deleted the session files and `media/`, answered, and exited with code 0. On `error` Harness sets the account back to linked. On success Harness deletes the account's saved messages.

## 4. Events

Every event has `type`: `state`, `linked`, `update` or `answer`. The Go program left out fields that were empty, zero or false, at the event's top level. Inside the objects of an `update`, every field is always present.

### `state`

| Field | Type | Present | Meaning |
|---|---|---|---|
| `state` | string | always | See below |
| `emoji` | string | with `linking` | The emoji the user must tap on the phone (`PROTOCOL.md` section 4) |
| `account` | string | sometimes | The linked account's name as the phone gives it; Harness keeps the last one it got |
| `error` | string | with `disconnected` and `unlinked`, when there is a reason | A reason for the user |

| `state` | Meaning | What Harness does |
|---|---|---|
| `linking` | Waiting for the user to tap the emoji. Sent again with a new emoji if the pairing restarts | Shows the emoji |
| `connecting` | Connecting to the phone | Shows it |
| `connected` | Connected, or catching up on older messages | Shows it |
| `disconnected` | Lost the connection; the program keeps trying | Shows the error |
| `unlinked` | The account is no longer linked: sign-in failed or was refused on the phone, the session was rejected, or the user signed out elsewhere. The program exits with code 0 right after | Sets `google_messages_linked` to `false` and shows the error |

Harness's own states `starting` (helper being built or started) and `unlinked` (no helper) never come from the helper. Harness clears the `emoji` and `error` it shows at every `state` event, so each event must repeat what still applies.

**Disagreement:** Harness also reads a `code` field (the QR code to scan), which the Google Messages helper never sends.

### `linked`

No other fields. Sent once the phone accepts the emoji. Harness sets `google_messages_linked` to `true`, shows `connecting`, and deletes every saved message, conversation, name and number of the `google_messages` service. The events held back during linking follow.

### `update`

What the account reports. Every field is optional at the top level, but the objects inside each list must have every field listed, except where a field is marked optional.

| Field | Type | Meaning |
|---|---|---|
| `people` | array of person | Names |
| `conversations` | array of conversation | Conversations, new or renamed |
| `messages` | array of message | New messages |
| `history` | boolean | The `messages` are older ones: from before the account was linked, or loaded to fill a gap. Harness saves them without opening a tab for the conversation |
| `edits` | array of edit | Changes to saved messages |
| `read_up_to` | array of read mark | The user read conversations on the phone |
| `phone_numbers` | array of phone number | Phone numbers of people |

**person**

| Field | Type | Meaning |
|---|---|---|
| `address` | string | The person's address (section 5) |
| `name` | string | Their name |
| `placeholder` | boolean | The name is only a phone number: Harness keeps it only while it knows no other name |

**Disagreement:** the Go program always sent `placeholder` false, even when the name was a number.

**Settled:** the Rust program sends `placeholder` true when the phone has no full name for the person, and the number as the name.

**conversation**

| Field | Type | Meaning |
|---|---|---|
| `address` | string | The conversation's address |
| `name` | string | Its name; empty keeps the name Harness has |
| `group` | boolean | More than one other person |

**message**

| Field | Type | Meaning |
|---|---|---|
| `conversation` | string | The conversation's address; a message for a conversation Harness does not know is dropped, so send the conversation first |
| `id` | string | The message's ID, unique within the conversation. A message already saved under this ID is ignored |
| `sender` | string | The sender's address; for the user, `@user:harness.invalid` from the Go program and `user` from the Rust program |
| `from_me` | boolean | Sent by the user |
| `read` | boolean | Already read |
| `kind` | string | `text`, `image`, `video`, `audio`, `document` or `sticker`; the Go program sent any other kind of file as `text` |
| `text` | string | The text, or the caption of a photo or file; empty when there is none |
| `file_name` | string | The file's name; empty for text |
| `mime` | string | The file's MIME type; empty for text |
| `sent_at` | integer | Seconds since 1970 |
| `service_data` | string | What `download` needs to find the file; empty for text |
| `email` | object, optional | Only for email; never sent by this helper |

A new message that is not `from_me` and not `history` opens the conversation's tab in Harness, unless the conversation is muted.

In the Go program each part of a phone message became its own `message`. A photo with a caption was then two messages with different `id`s. In the Rust program one phone message is one `message`: a photo's caption is its `text`.

A photo or file the phone has not yet uploaded first arrives as a `text` message reading "Waiting for attachment <file name>". It is replaced by an `edit` with `media` once the file is there.

**edit**

| Field | Type | Meaning |
|---|---|---|
| `conversation` | string | The conversation's address |
| `id` | string | The `id` of the message that changed |
| `sender` | string | The sender's address. Harness applies the edit only if the message is the user's own, or this matches its sender |
| `from_me` | boolean | Must match the saved message |
| `text` | string | The new text (for a deletion, anything; Harness keeps it) |
| `deleted` | boolean | The message was deleted |
| `media` | object, optional | A photo or file now takes the place of the message's content: {`kind`, `file_name`, `mime`, `service_data`}, as in message |

An edit without `media` marks the message edited, or deleted when `deleted` is true. An edit with `media` swaps the content without marking it edited.

**read mark**

| Field | Type | Meaning |
|---|---|---|
| `conversation` | string | The conversation's address |
| `at` | integer | Seconds since 1970; messages at or before it count as read |

**phone number**

| Field | Type | Meaning |
|---|---|---|
| `address` | string | A person's address |
| `number` | string | Their phone number, used to offer saving the person as a contact |

### `answer`

| Field | Type | Present | Meaning |
|---|---|---|---|
| `request` | integer | always | The command's `request` |
| `error` | string | on failure | A reason for the user; Harness shows it as it is |
| `script` | string | `sign_in`, `sign_in_check` | The bot check script |
| `file` | string | `download` | The file's path |

## 5. Values

### Addresses and IDs

Harness treats addresses and IDs as opaque strings. It stores them and gives them back in commands. They must stay the same for as long as an account stays linked, across restarts of the helper.

The Go program made them like this:

| Value | Form |
|---|---|
| Conversation address | `!` + unpadded base64url of SHA-256 of (the bridge library's ID of the conversation, a zero byte, the bridge library's ID of the login) + `:harness.invalid` |
| Person address | `@contact_` + unpadded base64url of the bridge library's ID of the participant + `:harness.invalid` |
| The user | `@user:harness.invalid` |
| Message ID | `$` + unpadded base64url of SHA-256 of (the conversation address, a zero byte, the bridge library's message ID, a zero byte, the part ID) |
| Sent message ID | `$` + random text |
| `service_data` of a file | `mxc://harness.invalid/` + the file's name in `media/` |

The Rust program's forms:

| Value | Form |
|---|---|
| Conversation address | `conversation:` + the phone's conversation ID |
| Person address | `participant:` + the phone's participant ID |
| The user | `user` |
| Message ID | The phone's message ID |
| Sent message ID | The phone's message ID, or a random UUID when the phone did not confirm it within 30 seconds |
| `service_data` of a file | JSON: {`file_id` at the relay, `key` base64, `message_id`, `part_id`, and `inline` base64 for small content sent inside the message} |

A replacement cannot read the Go program's session, so switching to it means linking again. Harness then deletes the old data at `linked`. So a replacement may pick its own forms, provided it keeps these rules:

- The user's own messages use one fixed `sender` address.
- Each conversation address is unique within the account; so is each message ID within its conversation.
- `service_data` holds what `download` needs.
- Harness looks for WhatsApp addresses ending in `@s.whatsapp.net` to find phone numbers. Other forms get their numbers from `phone_numbers`.

### Times

`sent_at` and `at` are whole seconds since 1970, UTC.

### Errors

`error` texts are shown to the user as they are, so they should be short sentences in plain words. What the Go program passed on included the reason a sign-in was refused on the phone (such as the wrong emoji being tapped), a failed send's reason, and a phone that stopped answering.

## 6. The bot check

When Google asks for the bot check (`PROTOCOL.md` section 5), the answer to `sign_in` carries `script`. Harness then:

1. Keeps the sign-in window open, hidden, at the page it reached, `messages.google.com`.
2. Runs the script there as an expression whose value is a promise, with the window's cookies.
3. Keeps the promise's result, written as JSON text, and reads it once a second for up to 40 seconds.
4. Sends that text as `result` in `sign_in_check`.
5. If nothing comes in 40 seconds, it stops with "Google's extra check did not finish. Try again."

The Go program's script resolved to an object whose `botguard_token` property held a JSON string. The helper reads the result back itself, so its form is the helper's own choice. The Rust program's script resolves to a plain object, with no JSON inside it:

- when the check worked: `answer`, the token; `salt`, the salt as text; and `headers`, an object of the browser's own `user-agent`, `sec-ch-ua`, `sec-ch-ua-mobile` and `sec-ch-ua-platform` values, all strings, keyed by header name;
- when it did not: `failure`, a text saying which step failed.

The script never rejects: any error becomes `failure`. It gives up after 25 seconds, well within Harness's 40, with `failure` "no answer within 25 seconds".

## 7. Shutdown

- Harness stops the helper by closing its standard input: when the user cancels linking or closes the sign-in window, when Harness quits, and after `unlink`.
- On end of input, the Go program cancelled a sign-in still waiting for the emoji, if it was started with `link` and was not yet linked. It then disconnected from the phone and exited with code 0. The account stays paired on the phone.
- After the helper's output ends, Harness kills the process if it still runs, and waits for it.
- The Rust program exits by itself with code 0 after `unlink` and after any `unlinked` state, as the Go program did. On end of input it cancels a sign-in still waiting for the emoji, giving that at most 5 seconds, then exits with code 0.

## 8. Stored files

All in the folder `<Harness data directory>/google_messages/`.

| File | Written by | Format | Access |
|---|---|---|---|
| `helper` | Harness (the Go build, before the Rust program) | The built Go program; Harness removes it when it builds the Rust program | as the build made it |
| `helper.log` | Harness, from the helper's standard error | Text: JSON log lines and plain messages | Harness's default; emptied at each start |
| `session.db`, `session.db-wal`, `session.db-shm` | Go program, formerly | SQLite in write-ahead-log mode, the bridge library's own tables. It holds the session of `PROTOCOL.md` section 6: keys, access token, cookies | user only (0600) |
| `media/` | Go program, formerly | One file per received photo or file, under a random name, as received from the phone after decryption | user only (0700 folder, 0600 files) |
| `google-messages-session.json` | Rust program | JSON: the session of `PROTOCOL.md` section 6 (request keys, refresh key, access token and its expiry, device addresses, cookies, the account's email address) | user only (0600) |
| `files/` | Rust program | One file per downloaded photo or file, named by a SHA-256 hash of its conversation and message, with the file's extension when it is plain letters and digits | user only (0700 folder, 0600 files) |

The Rust program deletes the Go program's `session.db*` files and `media/` at every start.

**Disagreement:** nothing deleted files from `media/` except linking again or `unlink`. It grew for as long as the account stayed linked.

**Settled in part:** the Rust program keeps only the files the user opened, in `files/`. Nothing else deletes them either.

A replacement may store its session in any format. It must keep it in this folder, readable by the user only, because it grants full access to the account's messages. It must also delete it on `link` and `unlink`.

Harness's own database keeps:

- the setting `google_messages_linked` (`true` or `false`);
- the service's rows, under `google_messages`, in its inbox tables: people, conversations, messages, phone numbers.

## 9. Disagreements at a glance

1. `read`: Harness's list is unordered, but the Go program used its last element as the newest and ignored `service_data` (section 3). Settled: the Rust program takes the newest it knows.
2. `download`: Harness sends `message_id`, which the Go program ignored (section 3). Settled: the Rust program uses it to download on request.
3. `sign_in_check`: a second `script` in its answer is ignored by Harness (section 3). Settled: the Rust program answers with `error` instead.
4. `state`: Harness reads `code`, never sent for Google Messages (section 4). Still so.
5. `people`: `placeholder` was always false from the Go program (section 4). Settled: the Rust program sets it.
6. Files in `media/` were never cleaned up (section 8). Settled in part: the Rust program keeps only the files opened, in `files/`, and still never cleans them up.
7. The helper is built from source at each start and runs only in development builds (section 1). This is a limit on both sides, not a disagreement. Still so.
8. Sending files: Harness had no command for it. Settled: `send_file` (section 3), used by the paperclip of a text chat's reply box.
