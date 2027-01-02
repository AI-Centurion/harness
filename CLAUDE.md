# Harness

## Releases
- Every push to `main` is released and tagged; never push a tag. The titles of the commits since the last tag set the version: `feat` gives a minor bump, any other type a patch.

## Text on the screen
- Keep it short. Put an explanation longer than one short sentence under an info icon (`src/HelpTip.tsx`), not in the page.

## Looking at the UI
- For visual checks, run the UI in a headless browser on the mocked back end, so no window opens over the user's work; not the real app with screen control.
- `npm run mock` opens `/mock.html`, the app with every command answered from fixtures in `src/mock/`. `?scenario=` picks the fixtures: `busy-queue` (the default), `empty`, `offline`, `guest` (busy-queue as an invited reader sees it), `new-project` (busy-queue on a project with no context yet, whose groups fill once one is added), or `many-pull-requests` (busy-queue on a project of three repositories with a pull request in every state). Add `&startup` to see the start-up animation, which it otherwise leaves out, `&follow=following` to follow someone in the shared chat, or `&follow=hidden` for the message an invited person gets when the presenter is on something they can't see. `&savedView=same-head`, `other-head` or `merged` opens a pull request on a saved view, with the quick status 1.5 seconds late and the full fetch 5: saved at its head commit, at an older one, or while open before it merged. `&messaging` turns messaging on, with made-up WhatsApp conversations and a made-up Google Drive. `&prsError` makes the harness folder's pull request list fail, for the warning on the Pull requests heading. `&rulesUpdate` shows the sidebar notice of a merged rules update, with one rule that came in and two the user kept; clicking it opens the Rules for agents section in Settings, where "Restore previous rules" puts back the rules from before. `&promptSize=amber` or `&promptSize=red` turns the prompt size ring in the name of an agent's Raw prompt tab from green to amber or red. In that tab, dark-mode-toggle shows a worker's prompt before and after trimming, "Talking about the queue's design" a conversation's, and "Talking about invoice rounding" (DeepSeek) an agent with no copies.
- `npm run e2e` opens each scenario in Chromium at desktop and phone sizes and checks for sideways scrolling and clipped text (run `npx playwright install chromium` once first). It compares the screenshots only on Linux, where they were taken: run it on GitHub with `harness-command run-on-github "npm run e2e"`. On this Mac it waits while another working tree runs it or `harness-command check`; `npx playwright test` does not, so do not run it directly.
- After an intended change, `harness-command run-on-github "npm run e2e:update"` takes the screenshots again on GitHub and pushes the changed ones to your branch; then `git pull`. On this Mac `npm run e2e:update` writes nothing. A worker on a GitHub runner runs `npm run e2e:update` itself, then commits and pushes the changed screenshots.

## Relay
- The relay is in `relay/`: a Cloudflare Worker with one Durable Object per Mac (`relay/src/room.ts`). Its WebSocket routes are `/r/<room>/mac`, `/r/<room>/device` and `/r/<room>/runner` (`relay/src/index.ts`).
- Harness deploys the relay to each owner's own Cloudflare account (`src-tauri/src/remote/own_relay/deploy.rs`). A deployed relay serves only its owner's room.
- GitHub Actions runners already join through the relay: commit `562e59bb` gives a runner its own connection on it.
