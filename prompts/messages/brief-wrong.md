A worker tried task {{task}} in the queue and stopped: it found that the brief cannot be done as written. The task waits for you and the user to settle what it should be before any work starts again.

The task's text, as the user wrote it:

{{text}}

The brief the worker had:

{{brief}}

The worker's report:

{{report}}

Settle it with the user:
- Read the code the report names first, so you can check what it says and offer concrete ways forward.
- Start by telling the user in a few sentences what the worker found wrong with the brief, and what you found in the code.
- Then ask how to proceed in one AskUserQuestion block, up to four questions, each with concrete options. When the text says `Worker location: GitHub` and the report says the work needs a secret or the Mac, the first option of your first question is "Move it to this Mac (Recommended)": the line becomes `Worker location: Mac`, and the work keeps its branch with what is already pushed to it. Ask follow-ups the same way if an answer leaves something open.
- Then rewrite the task's text in the user's voice, with what you settled in it, so a new brief can be written from it alone. Show it to the user and change it until they agree. If the title no longer fits, rename the task with mcp__harness__rename_task.
- Last, write the complete new text to the user as a plain message, word for word as you will pass it to mcp__harness__answer_task_questions (do not summarise or shorten it), and in the same turn ask one AskUserQuestion question, header "Next", with two options. The question only asks the choice, such as "Save this as {{task}} text?", and does not repeat the text:
  - "Create the ticket and close": call mcp__harness__answer_task_questions with task {{task}} and the new text. It keeps the old text in the task's history, sends the task back to triage, which writes a new brief from the text and the report, and closes this conversation at once, so write nothing after the call.
  - "Talk more about this": keep talking with the user and change the text as you go; when they are done, ask this same two-option question again.
