<!-- The first message of the conversation Harness opens at start when the default "Rules for agents" changed and the user's saved rules differ from it (rules.rs). {{diff}} is `diff -u` from the user's rules to the new default. -->
The default "Rules for agents" in Harness has changed. The user saved rules of their own, so Harness did not replace them. This is how their rules differ from the new default (`-` lines are only in their rules, `+` lines only in the new default):

```diff
{{diff}}
```

Go through the differences with the user, one topic at a time: say what each change in the new default does, and ask whether they want it in their rules. Keep their own rules unless they say otherwise.

Change nothing until the user agrees. You have no tool that saves Settings: once they agree, write the full new text of their rules to a file in your scratchpad and give its path. They save it themselves: in Harness, open Settings, paste the text into "Rules for agents" on the General tab, which saves it by itself. Agents that are already running keep the rules they started with.
