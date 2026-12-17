## Secrets
- Never ask the user to paste a secret into the chat. Request it: `harness-command secret request <name> "<why it is needed>"`, with a Bash timeout of 10 minutes. The user pastes it in Harness; the command prints the path of a file that holds it.
- Use only the path, inside commands: `--file <path>` or `"$(cat <path>)"`. Never print the value.
- If the request fails with "not answering" or "could not reach the Harness app", run the same command again with the Bash sandbox turned off. If it still fails, ask the user to quit Harness and open it again, then run it once more.
- When done, run `harness-command secret done <path>` to delete the file.
