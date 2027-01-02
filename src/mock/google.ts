import type { DriveItem, DriveKind, GoogleStatus } from "../google/types";

// The Google commands answered with a made-up account and Drive.
const DAY = 86_400_000;
const item = (id: string, name: string, kind: DriveKind, owner: string | null, daysAgo: number | null): DriveItem => ({
  id, name, kind, link: `https://drive.google.com/open?id=${id}`, owner, opened_at: daysAgo === null ? null : new Date(Date.now() - daysAgo * DAY - 60_000).toISOString(),
});
const ITEMS = [
  item("brief", "Recipe app brief", "doc", "Priya", 0),
  item("prices", "Ingredient prices 2027", "sheet", "you", 1),
  item("recipe-app", "Recipe app", "folder", null, 2),
  item("launch-plan", "Launch plan", "slides", "Daniel", 3),
  item("interviews", "Interview notes", "doc", "you", 8),
  item("launch-checklist", "Launch checklist", "doc", "you", 9),
  item("launch-assets", "Launch assets", "folder", null, null),
  item("launch-budget", "Launch budget", "sheet", "Priya", 40),
];
const OPENED_LAST = 5;

// `addContext` puts a path on a project's context.
export function googleAnswers(addContext: (project: string, path: string) => boolean) {
  let status: GoogleStatus = { email: "will@acme.test" };
  return {
    google_status: () => status,
    google_sign_in: () => (status = { email: "will@acme.test" }),
    google_cancel_sign_in: () => null,
    google_sign_out: () => (status = { email: null }),
    recent_drive_items: () => ITEMS.slice(0, OPENED_LAST),
    find_drive_items: (a: Record<string, unknown>) => {
      const query = String(a.query).toLowerCase();
      return ITEMS.filter((i) => i.name.toLowerCase().includes(query) || query.endsWith(`=${i.id}`));
    },
    add_drive_context: (a: Record<string, unknown>) => {
      const found = ITEMS.find((i) => i.id === a.file);
      if (!found) throw "Google refused this: File not found.";
      return addContext(String(a.id), `/Users/me/harness-harness/projects/${a.id}/google-drive/${found.name}`);
    },
  };
}
