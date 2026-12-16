import { type ChatInfo, type ChatProject } from "./types";

// The names of a chat's projects, in its order; a project this window cannot see is left out.
export const contextProjects = (chat: ChatInfo, projects: ChatProject[]) => chat.projects.flatMap((id) => projects.filter((p) => p.id === id));
