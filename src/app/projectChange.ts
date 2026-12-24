import { type Project } from "../util";
import { AUTO } from "../accountNames";

// `projects` with `change` made to project `id`.
export const patchProject = (id: string, change: Partial<Project>) => (projects: Project[]) => projects.map((p) => (p.id === id ? { ...p, ...change } : p));

// The change set_project_account makes: Automatic on, else Automatic off and the account (none for the main login).
export const accountChange = (account: string): Partial<Project> => (account === AUTO ? { automatic: true } : { automatic: false, account: account || null });
