Task {{task}} in the queue was unclear, so it waits for the user's answers before any work starts. Its text:

{{text}}

The triager's questions, and the user's answers from the task's page:

{{answers}}

Finish it with the user:
- Rewrite the task's text in the user's voice, with the answers in it, so it no longer needs the questions. Read code only when an answer leaves something you cannot write without it; if an answer leaves something open, ask in one AskUserQuestion block.
- Show the new text to the user and change it until they agree.
- Then call mcp__harness__answer_task_questions with task {{task}} and the new text. It keeps the old text in the task's history and sends the task back to triage. Tell the user it is done; there is nothing more to do here.
