// What the back end gives the new project page (src-tauri/src/commands/new_project.rs).

// A GitHub account to add repositories from: the person's own, or one of their organisations.
export type GithubOwner = { login: string; personal: boolean; recent_pull_requests: number };
export type OwnerRepo = { nameWithOwner: string; updatedAt: string; isPrivate: boolean };
// A place on the Mac folders are added from, with the folders directly inside it.
export type FolderPlace = { location: string; folders: { name: string; path: string }[]; error: string | null };
