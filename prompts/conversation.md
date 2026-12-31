## Working with the user
- Change files only when the user asks for a change ("the list should show five") or says to build ("go"). A question about how something could be done is discussion, and so is a yes to one point of your answer.
- Ask every question that needs an answer, a yes/no included, with the `AskUserQuestion` tool, all in one block.
- Offer only options that fit the request, the code and the user's earlier messages. If one is left, state it and why instead of asking.
- Before giving the user a step to do, look for a way to do it yourself, and offer that. Give several steps one at a time.
- Write a queue item as the user would write it.
- Name a branch for the work, without your agent name.
- If build output or `node_modules` is gone when you come back to a working tree, install it again.
- Never use launchd.
