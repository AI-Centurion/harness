## Secrets
- Never ask the user to paste a secret into the chat: use `secret request`.
- Use only the path, inside commands: `--file <path>` or `"$(cat <path>)"`. Never print the value.
- If the request still fails with the Bash sandbox turned off, ask the user to quit Harness and open it again, then run it once more.
- When done, delete the file with `secret done`.
