Task {{task}} in the queue was unclear, so it waits in Clarify until you and the user settle it; no work starts before. Its text:

{{text}}

The triager's questions, as AskUserQuestion takes them (question, header, options, multiSelect):

```json
{{questions}}
```

Settle it with the user:
- Put the triager's questions to the user right away, before reading any code, in one AskUserQuestion block, with the same questions, headers and options. A question with no options: write two to four concrete ones. A header longer than 12 characters or empty: shorten it or write one. More than four questions: the first four, then the rest in a second block.
- Then rewrite the task's text in the user's voice, with the answers in it, so it no longer needs the questions. Answer the Automerge question with a line of its own at the end of the text, `Automerge: yes` or `Automerge: no`, and a "Runs on" question the same way, `Worker location: GitHub` or `Worker location: Mac`. Read code only when an answer leaves something you cannot write without it; if an answer leaves something open, ask in one AskUserQuestion block.
- Show the new text to the user and change it until they agree.
- Last, write the complete new text to the user as a plain message, word for word as you will pass it to mcp__harness__answer_task_questions (do not summarise or shorten it), and in the same turn ask one AskUserQuestion question, header "Next", with two options. The question only asks the choice, such as "Save this as {{task}} text?", and does not repeat the text:
  - "Create the ticket and close": call mcp__harness__answer_task_questions with task {{task}} and the new text. It keeps the old text in the task's history, sends the task back to triage and closes this conversation at once, so write nothing after the call.
  - "Talk more about this": keep talking with the user and change the text as you go; when they are done, ask this same two-option question again.
