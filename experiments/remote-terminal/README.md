# Remote worker test

See [the brief](../../docs/remote-claude-terminal.md). Throwaway code, not part of the app.

1. Deploy the relay under another name:
   `cd relay && npm ci && npm run build && npx wrangler deploy --name harness-relay-terminal-test`
2. Make the keys: `node experiments/remote-terminal/settings.mjs <relay address> <settings file outside the repository>`
3. Give the relay its room: repeat step 1's deploy with `--var OWNER_ROOM:<room from the file>`
4. Set the repository secrets `TERMINAL_TEST_RELAY_URL`, `TERMINAL_TEST_ROOM` and `TERMINAL_TEST_ENCRYPTION_KEY`.
5. `node experiments/remote-terminal/take-over.mjs <settings file> <item number>`, then add or start that item in
   Harness.
6. Push a commit with `[start-terminal]` in its message to the branch `remote-claude-terminal-test`.

Afterwards delete the test relay (`npx wrangler delete --name harness-relay-terminal-test`) and the three secrets.
