import { invoke, isRemote } from "../transport";
import { usePoll, type View } from "../util";
import { ArtifactIcon, ExternalIcon } from "../icons";
import { Group } from "./Group";

export function ArtifactsGroup({ project, sessionId, open, rowKey, view, onView }: { project: string; sessionId: string | null | undefined; open: boolean; rowKey: string; view: View | null; onView: (v: View) => void }) {
  // Relaxed: a first scan reads the whole transcript, and artifacts are published rarely.
  const [artifactsResult, artifactsFetches, artifactsBusy] = usePoll<{ title: string; url: string }[]>("session_artifacts", sessionId ?? "", open && !!sessionId, 15000);
  const artifacts = Array.isArray(artifactsResult) ? artifactsResult : [];
  const currentArtifact = view?.session === rowKey ? view.artifact : undefined;
  return (
    <Group project={project} text="Artifacts" icon={<ArtifactIcon />} fetches={artifactsFetches} busy={artifactsBusy} count={Array.isArray(artifactsResult) ? artifacts.length : undefined}>
      <ul>
        {artifacts.map((a) => (
          <li key={a.url} className="artifact-row" title={a.url}>
            <button
              className="item artifact"
              aria-current={currentArtifact === a.url ? "true" : undefined}
              // A phone has no artifact webview (see open_artifact in main.rs), so it opens the page in its browser.
              onClick={() => (isRemote ? invoke("open_url", { url: a.url }) : onView({ session: rowKey, artifact: a.url, label: a.title }))}
            >
              <span className="label">{a.title}</span>
            </button>
            <button className="remove" aria-label="Open in browser" title="Open in browser" onClick={() => invoke("open_url", { url: a.url })}>
              <ExternalIcon />
            </button>
          </li>
        ))}
      </ul>
    </Group>
  );
}
