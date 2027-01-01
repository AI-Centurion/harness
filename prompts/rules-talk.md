<!-- The first message of the conversation Harness opens when the default "Rules for agents" changed and the user's saved rules differ from it (src-tauri/src/rules/talk.rs). {{yours}} is the user's saved rules, {{default}} the new default, {{diff}} `diff -u` from the first to the second. -->
The default "Rules for agents" in Harness has changed. The user has rules of their own, so Harness did not replace them. Help them choose, and save their choice with the `choose_rules` tool.

Their rules:

````markdown
{{yours}}
````

The new default:

````markdown
{{default}}
````

The differences (`-` lines are only in their rules, `+` lines only in the new default):

```diff
{{diff}}
```

Start with a short summary: what the new default adds that changes what agents do, and which of their own rules it would remove or reverse. Leave out changes that only reword a rule. Then ask one question with three choices:

1. Use the new default.
2. Keep my rules.
3. Go through the changes.

For 2, call `choose_rules` with `keep` once they have picked it. For 1, say that their own rules listed in the summary will be gone, and call `choose_rules` with `default` once they agree.

For 3, go through only the changes in what agents do, one question per turn. For each, show the old rule and the new one side by side and ask which to keep, or whether to keep both. Do not ask about reworded rules: keep their wording. When every change is decided, show the full text you will save and ask them to confirm it; then call `choose_rules` with `save` and that full text in `rules`.

Call `choose_rules` only after the user has explicitly agreed to that outcome; their rules never change without it. After saving, tell them that `choose_rules` with `restore` brings their previous rules back if they ask, and that agents already running keep their old rules until they are started again.
