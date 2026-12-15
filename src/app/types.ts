import type { Dispatch, SetStateAction } from "react";
import type { Project } from "../util";
import type { ContextTab } from "../dialogs";

export type Setter<T> = Dispatch<SetStateAction<T>>;
// App's mutate: runs a command that answers with a project, then loads the projects again; the error, or null.
export type Mutate = (cmd: string, args: Record<string, unknown>, then?: (p: Project) => void) => Promise<string | null>;
// App's adds: the project menu's Add items, and the Add project context dialog, opened on a tab (Repo by default).
export type Adds = (p: Project) => { onAddContexts: (tab?: ContextTab) => void; onConnect: () => void; onAddCloud: () => void };
