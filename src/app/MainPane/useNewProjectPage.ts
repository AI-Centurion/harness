import { useState } from "react";
import type { Project, View } from "../../util";

// Whether the main pane shows the new project page of `selected`: while the project is `empty`, and, once something
// was added from the page, until the pane shows something else, so the page's banner can offer the next step.
// `keep` is called as the page adds.
export function useNewProjectPage(selected: Project | null | undefined, empty: boolean, view: View | null) {
  const [kept, setKept] = useState<KeptPage | null>(null);
  const shown = !!selected && (empty || isKeptFor(kept, selected.id, view));
  const keep = () => selected && setKept({ project: selected.id, session: view?.session });
  return { shown, keep };
}

// The project whose page stays after an add, and the session the pane showed then.
type KeptPage = { project: string; session: string | undefined };

// Whether the page kept for `kept` still shows on `view`: the same project and session, and nothing else opened.
function isKeptFor(kept: KeptPage | null, project: string, view: View | null) {
  return kept?.project === project && kept.session === view?.session && showsOnlyASession(view);
}

const showsOnlyASession = (view: View | null) => !view || Object.keys(view).every((k) => k === "session");
