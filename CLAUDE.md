# Harness

## Releases
- Every push to `main` is released and tagged; never push a tag. The titles of the commits since the last tag set the version: `feat` gives a minor bump, any other type a patch.

## Looking at the UI
- For visual checks, run the UI in a headless browser on the mocked back end, so no window opens over the user's work; not the real app with screen control.
- `npm run mock` opens `/mock.html`, the app with every command answered from fixtures in `src/mock/`. `?scenario=` picks the fixtures: `busy-queue` (the default), `empty`, `offline`, or `guest` (busy-queue as an invited reader sees it). Add `&startup` to see the start-up animation, which it otherwise leaves out.
- `npm run e2e` screenshots each scenario in WebKit at desktop and phone sizes and checks for sideways scrolling and clipped text (run `npx playwright install webkit` once first). After an intended change, `npm run e2e:update` writes the screenshots again. Both wait while another working tree on this Mac runs them or `harness-command check`; `npx playwright test` does not, so do not run it directly.
