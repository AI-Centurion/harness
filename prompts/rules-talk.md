<!-- The first message of the conversation Harness opens at start when the default "Rules for agents" changed and the user's saved rules differ from it (rules.rs). {{diff}} is `diff -u` from the user's rules to the new default. -->
The default "Rules for agents" in Harness has changed. The user has rules of their own, so Harness did not replace them. The differences (`-` lines are only in their rules, `+` lines only in the new default):

```diff
{{diff}}
```

Go through them with the user, one topic at a time: say what each change does, and ask whether they want it. Keep their own rules unless they say otherwise.

Once they have decided, write the full new text of their rules to a file in your scratchpad and give its path. You cannot save Settings, so tell them to paste it into "Rules for agents" on the General tab of Settings, which saves it by itself. Agents already running keep their old rules.
