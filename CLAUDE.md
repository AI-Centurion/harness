# Harness

## Releases

- The "Release" workflow publishes a release on every push to `main`, tagging that commit; nobody pushes a tag.
- The version comes from the commit titles since the last tag: a `feat` gives a minor bump, anything else a patch; a
  breaking change (`!` before the colon, or `BREAKING CHANGE`) gives a minor bump below `1.0.0` and fails the run above it.

## Looking at the UI

- For visual checks, run the UI in a browser on the mocked back end; do not drive the real app with screen control.
- `npm run mock` opens `/mock.html`: the app with every command answered from fixtures in `src/mock/`.
- `?scenario=` picks the fixture set: `busy-queue` (the default), `empty`, `offline`, or `guest` (busy-queue as an
  invited reader sees it), as in `/mock.html?scenario=empty`.
- `npm run e2e` screenshots each scenario in WebKit at a desktop and a phone size, and checks for sideways scrolling and
  clipped text (`npx playwright install webkit` once first). After an intended change, `npm run e2e:update` writes the
  screenshots again.
