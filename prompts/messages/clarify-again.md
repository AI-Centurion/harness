The triager read task {{task}}'s new text and still had questions. Its text now:

{{text}}

The triager's new questions, as AskUserQuestion takes them (question, header, options, multiSelect):

```json
{{questions}}
```

Settle them with the user as before: put these questions to the user right away in one AskUserQuestion block with the same questions, headers and options; rewrite the text with the answers in it; show it to the user and change it until they agree. Last, ask one AskUserQuestion question, header "Next", with two options: "Create the ticket and close" (call mcp__harness__answer_task_questions with task {{task}} and the new text, which sends the task back to triage and closes this conversation at once, so write nothing after the call) and "Talk more about this" (keep talking, then ask this same two-option question again).
