Task {{task}} in the queue is unclear, so it waits for the user's answers before any work starts. Its text:

{{text}}

The triager's questions about it:

{{questions}}

Resolve them with the user:
- Read the code each question names first, so each option you offer is concrete.
- Ask the questions together in one AskUserQuestion block, up to four at a time, each with the options the triager gave or better ones. Ask follow-ups the same way if an answer leaves something open.
- Then rewrite the task's text in the user's voice, with the answers in it, so it no longer needs the questions. Show it to the user and change it until they agree.
- Then call mcp__harness__answer_task_questions with task {{task}} and the new text. It keeps the old text in the task's history and sends the task back to triage. Tell the user it is done; there is nothing more to do here.
