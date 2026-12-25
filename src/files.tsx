import { type ReactNode, useEffect, useMemo, useRef, useState, type CSSProperties } from "react";
import { invoke } from "./transport";
import { usePoll } from "./util";
import { highlight, lowlight, Markdown } from "./markdown";
import { RequestDialog } from "./diff";
import { useShowPane } from "./chat";
import { FileGitHubButton } from "./FileGitHubButton";
import { FileImage } from "./FileImage";
import { StartChatButton } from "./StartChatButton";
import { isImage } from "./diff/files";
import { useFollowedSet } from "./follow/screenStates";

export type DirEntry = { name: string; path: string; dir: boolean };

// `s` with `key` added, or taken out if it was there.
export function toggled(s: Set<string>, key: string) {
  const next = new Set(s);
  if (!next.delete(key)) next.add(key);
  return next;
}

// The files and folders in `dir` (none for null), from browse_files: null while loading, or the error message.
export function useDir(id: string, dir: string | null) {
  const [entries, setEntries] = useState<DirEntry[] | string | null>(null);
  useEffect(() => {
    setEntries(null);
    if (dir === null) return;
    let stale = false;
    invoke<DirEntry[]>("browse_files", { id, dir }).then(
      (e) => !stale && setEntries(e),
      (e) => !stale && setEntries(String(e)),
    );
    return () => void (stale = true);
  }, [id, dir]);
  return entries;
}

// The files and folders under a working tree or context row of the session panel, `depth` steps in. A folder
// loads when it opens and opens in place; a file opens in the main area.
export function FileTree({
  project,
  dir,
  depth,
  current,
  onOpen,
}: {
  project: string;
  dir: string;
  depth: number;
  // The file open in the main area, if it came from a file tree.
  current?: string;
  onOpen: (path: string, name: string) => void;
}) {
  const entries = useDir(project, dir);
  const [expanded, setExpanded] = useFollowedSet(`folder:${dir}`, [], { ownerOnly: true });
  if (!Array.isArray(entries) || !entries.length)
    return <TreeNote depth={depth} text={entries === null ? "Loading…" : typeof entries === "string" ? entries : "Nothing to show in this folder."} />;
  return (
    <ul className="file-tree">
      {entries.map((e) => (
        <TreeRow
          key={e.path}
          name={e.name}
          title={e.path}
          dir={e.dir}
          open={expanded.has(e.path)}
          current={current === e.path}
          depth={depth}
          onClick={() => (e.dir ? setExpanded((s) => toggled(s, e.path)) : onOpen(e.path, e.name))}
        >
          <FileTree project={project} dir={e.path} depth={depth + 1} current={current} onOpen={onOpen} />
        </TreeRow>
      ))}
    </ul>
  );
}

// A file tree's line in place of its rows: loading, an error, or that there is nothing to show.
function TreeNote({ depth, text }: { depth: number; text: string }) {
  return (
    <p className="muted file-tree-note" style={{ "--depth": depth } as CSSProperties}>
      {text}
    </p>
  );
}

// One row of a file tree, `depth` steps in: a folder opens in place to show `children`, a file opens in the main area.
function TreeRow(props: { name: string; title: string; dir: boolean; open: boolean; current: boolean; depth: number; onClick: () => void; children: ReactNode }) {
  const { dir, open } = props;
  return (
    <li title={props.title}>
      <button
        className={dir ? "item tree" : "item tree-file"}
        style={{ "--depth": props.depth } as CSSProperties}
        aria-expanded={dir ? open : undefined}
        aria-current={!dir && props.current ? "true" : undefined}
        onClick={props.onClick}
      >
        <span className="expand" aria-hidden="true">
          {dir && (open ? "−" : "+")}
        </span>
        <span className="label">{props.name}</span>
      </button>
      {dir && open && props.children}
    </li>
  );
}

// A file a branch changed, as src-tauri/src/git.rs `branch_changes` lists it: `status` is "", added, deleted or
// renamed, and `from` its old path.
export type ChangedFile = { path: string; from: string; status: "" | "added" | "deleted" | "renamed" };

// A folder or file of a list of changed files: a file has `file`, a folder `children`.
type PathNode = { name: string; path: string; file?: ChangedFile; children: PathNode[] };

// `files` as a tree of folders and files, folders first in each, then by name.
export function buildPathTree(files: ChangedFile[]): PathNode[] {
  const root: PathNode = { name: "", path: "", children: [] };
  for (const f of files) {
    const parts = f.path.split("/");
    let node = root;
    parts.forEach((name, i) => {
      const file = i === parts.length - 1 ? f : undefined;
      let next = file ? undefined : node.children.find((c) => !c.file && c.name === name);
      if (!next) node.children.push((next = { name, path: parts.slice(0, i + 1).join("/"), file, children: [] }));
      node = next;
    });
  }
  const sorted = (nodes: PathNode[]): PathNode[] =>
    nodes.sort((a, b) => Number(!!a.file) - Number(!!b.file) || a.name.localeCompare(b.name)).map((n) => ({ ...n, children: sorted(n.children) }));
  return sorted(root.children);
}

// Folders of changed files, open until clicked, in the rows FileTree draws.
function ChangedFileTree({ branch, nodes, depth, current, onOpen }: { branch: string; nodes: PathNode[]; depth: number; current?: string; onOpen: (f: ChangedFile) => void }) {
  const [shut, setShut] = useFollowedSet(`changed-files:${branch}:${nodes[0]?.path}`, [], { ownerOnly: true });
  return (
    <ul className="file-tree">
      {nodes.map((n) => (
        <TreeRow
          key={n.path}
          name={n.name}
          title={n.file?.status ? `${n.path} (${n.file.status})` : n.path}
          dir={!n.file}
          open={!shut.has(n.path)}
          current={current === n.path}
          depth={depth}
          onClick={() => (n.file ? onOpen(n.file) : setShut((s) => toggled(s, n.path)))}
        >
          <ChangedFileTree branch={branch} nodes={n.children} depth={depth + 1} current={current} onOpen={onOpen} />
        </TreeRow>
      ))}
    </ul>
  );
}

// The files `branch` of the repository at `cwd` changed since it left its base branch, read once when it is shown. They
// come from git, not the disk, as the branch may not be checked out anywhere.
export function BranchFileTree({ cwd, branch, current, onOpen }: { cwd: string; branch: string; current?: string; onOpen: (f: ChangedFile) => void }) {
  const [files, setFiles] = useState<ChangedFile[] | string | null>(null);
  useEffect(() => {
    let live = true;
    invoke<{ base: string; files: ChangedFile[] }>("branch_changes", { cwd, branch }).then(
      (c) => live && setFiles(c.files),
      (e) => live && setFiles(String(e)),
    );
    return () => void (live = false);
  }, [cwd, branch]);
  const nodes = useMemo(() => (Array.isArray(files) ? buildPathTree(files) : []), [files]);
  if (!nodes.length) return <TreeNote depth={1} text={files === null ? "Loading…" : typeof files === "string" ? files : "This branch changes no files."} />;
  return <ChangedFileTree branch={branch} nodes={nodes} depth={1} current={current} onOpen={onOpen} />;
}

// The artifact webview's calls, one at a time, so a hide never lands after the show that followed it.
let artifactCalls: Promise<unknown> = Promise.resolve();
function artifactCall(cmd: string, args: Record<string, unknown>) {
  const call = artifactCalls.then(() => invoke(cmd, args));
  artifactCalls = call.catch(() => {});
  return call;
}

// An artifact's claude.ai page: a native webview (see open_artifact in main.rs) laid over this placeholder. It draws
// above all HTML, so it hides while a dialog or menu is open, and when the view changes. Its header names it and has
// Chat.
export function ArtifactView({ url, name, onChat }: { url: string; name: string; onChat: (text: string) => Promise<boolean> }) {
  const box = useRef<HTMLDivElement>(null);
  useShowPane({ kind: "artifact", key: url, name, pane: null });
  const [error, setError] = useState<string | null>(null);
  useEffect(() => {
    const el = box.current!;
    let covered = false;
    // Also covered when the phone layout shows the sidebar and hides the main area.
    const isCovered = () => !!document.querySelector("dialog[open], [role=menu]") || getComputedStyle(el).visibility === "hidden";
    const place = () => {
      covered = isCovered();
      const r = el.getBoundingClientRect();
      artifactCall("place_artifact", { bounds: covered ? null : [r.x, r.y, r.width, r.height] });
    };
    const r = el.getBoundingClientRect();
    setError(null);
    artifactCall("open_artifact", { url, bounds: [r.x, r.y, r.width, r.height] }).then(place, (e) => setError(String(e)));
    const resize = new ResizeObserver(place);
    resize.observe(el);
    window.addEventListener("resize", place);
    // Every DOM change lands here; only a dialog or menu opening or closing, or the main area hiding, moves the webview.
    const overlays = new MutationObserver(() => {
      if (covered !== isCovered()) place();
    });
    overlays.observe(document.body, { subtree: true, childList: true, attributes: true, attributeFilter: ["open", "class"] });
    return () => {
      resize.disconnect();
      window.removeEventListener("resize", place);
      overlays.disconnect();
      artifactCall("place_artifact", { bounds: null });
    };
  }, [url]);
  return (
    <div className="pane">
      <header className="diff-head">
        <h2>{name}</h2>
        <div className="actions">
          <StartChatButton text={`About the Claude artifact "${name}", at ${url}.`} onChat={onChat} />
        </div>
      </header>
      <div ref={box} className="pane">
        {error && <p className="error">{error}</p>}
      </div>
    </div>
  );
}

// A Markdown file in a session's folder, read-only, refreshed every 2 seconds so the agent's edits
// show. An unchanged answer draws nothing new, so the reader keeps their place.
// `tree`: the file came from a file tree in the session panel; it may be any file in the project's folders or their
// working trees. Markdown is rendered and an image drawn; any other file shows as plain text.
// Whole-file syntax colouring; memo on text and path so the 2-second poll does not highlight a 256 KB file again.
function FileText({ text, path }: { text: string; path: string }) {
  const ext = /\.([^./]+)$/.exec(path)?.[1]?.toLowerCase();
  const lang = ext && lowlight.registered(ext) ? ext : null;
  const body = useMemo(() => (lang ? highlight(lang, text) : text), [lang, text]);
  return <pre className="file-text">{body}</pre>;
}

// A text file: Markdown rendered, anything else coloured as code, with a note when it was cut short.
function FileContents({ file, path }: { file: { text: string; truncated: boolean }; path: string }) {
  return (
    <>
      {/\.(md|markdown)$/i.test(path) ? <Markdown text={file.text} /> : <FileText text={file.text} path={path} />}
      {file.truncated && <p className="muted">This file is longer than 256 KB; the rest is not shown.</p>}
    </>
  );
}

export function FileView({ cwd, path, name, project, tree, onSent, onChat }: { cwd: string; path: string; name: string; project: string; tree?: boolean; onSent: () => void; onChat: (text: string) => Promise<boolean> }) {
  // An image from a file tree is drawn, not polled as text.
  const image = !!tree && isImage(path);
  const [file] = usePoll<{ text: string; truncated: boolean }>(tree ? "read_file" : "read_markdown", cwd, !image, 2000, undefined, path, 0, project);
  useShowPane({ kind: "file", key: tree ? `tree\n${project}\n${path}` : `md\n${cwd}\n${path}`, name, pane: null });
  const [asking, setAsking] = useState(false);
  // Focus returns here when the dialog closes; WebKit does not focus a button on click, so it is not
  // read from document.activeElement.
  const button = useRef<HTMLButtonElement>(null);

  if (!image && file === null) return <p className="muted">Loading…</p>;
  if (typeof file === "string") return <p className="muted">{file}</p>;
  return (
    <div className="pane file-view">
      <header className="diff-head">
        <h2>{name}</h2>
        <div className="actions">
          <FileGitHubButton project={project} path={path} />
          <StartChatButton text={fileChatText(cwd, path, tree)} onChat={onChat} />
          <button ref={button} className="primary" onClick={() => setAsking(true)}>
            Request changes
          </button>
        </div>
      </header>
      <div className="log" tabIndex={0} aria-label={`Contents of ${name}`}>
        {image ? <FileImage project={project} path={path} name={name} /> : file && <FileContents file={file} path={path} />}
      </div>
      {asking && (
        <RequestDialog
          project={project}
          draft={`request:${path}`}
          label={`What should change in ${name}?`}
          note="Added to the bottom of the project's queue."
          onSend={(text) => invoke("add_queue_item", { project, text: `${path}: ${text}`, images: [] })}
          onSent={onSent}
          onClose={() => {
            setAsking(false);
            button.current?.focus();
          }}
        />
      )}
    </div>
  );
}

// What a chat about a file starts with: its full path. A file tree's path is already one; any other is in `cwd`.
const fileChatText = (cwd: string, path: string, tree?: boolean) =>
  tree ? `About the file ${path}, opened from the project's file tree.` : `About the file ${cwd}/${path}.`;
