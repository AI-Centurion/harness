<!-- Added by triage_message.rs `latest_change` to a triager's message when the user edited the item's brief by hand
(`edit_queue_brief`). `{{current}}` is the current brief: the item's fields, then the user's text. -->
The user edited the brief below by hand. Do not write a new brief: keep their text word for word. Return its `## Files` lines as files and the rest of it, without the `## Approach` heading, as approach. Then fill in or fix only the fields that their text leaves open or no longer matches: name, description, persona, model, size, category and automerge, each with its reason. Automerge is your recommendation: unless the text already holds the user's `Automerge:` answer, ask the Automerge question in clarify.

{{current}}
