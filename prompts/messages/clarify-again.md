The triager read task {{task}}'s new text and still had questions. Its text now:

{{text}}

The triager's new questions, as AskUserQuestion takes them (question, header, options, multiSelect):

```json
{{questions}}
```

Settle them with the user as before: put these questions to the user right away in one AskUserQuestion block with the same questions, headers and options; rewrite the text with the answers in it, the Automerge answer as a line of its own at the end, `Automerge: yes` or `Automerge: no`, and a "Runs on" answer the same way, `Worker location: GitHub` or `Worker location: Mac`; show it to the user and change it until they agree. Last, write the complete new text to the user as a plain message, word for word as you will pass it to mcp__harness__answer_task_questions (do not summarise or shorten it), and in the same turn ask one AskUserQuestion question, header "Next", that only asks the choice, such as "Save this as {{task}} text?", and does not repeat the text, with two options: "Create the ticket and close" (call mcp__harness__answer_task_questions with task {{task}} and the new text, which sends the task back to triage and closes this conversation at once, so write nothing after the call) and "Talk more about this" (keep talking, then ask this same two-option question again).
