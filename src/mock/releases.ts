import { type ReleaseHistory } from "../about/useReleaseHistory";

// The About dialog's releases: one change came from a contributor's fork, so its row links their GitHub profile.
export const RELEASE_HISTORY: ReleaseHistory = {
  seen: null,
  notes: [
    {
      version: "0.0.0",
      published: "2026-12-01T00:00:00Z",
      items: [
        { text: "feat: build a filed feature request in a fork and open its pull request", contributor: "octo-contributor" },
        { text: "fix: keep the queue order after a restart" },
        { text: "chore: bump dependencies" },
      ],
    },
  ],
};
