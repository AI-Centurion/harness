import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { invoke } from "./transport";
import { copyText } from "./clipboard";
import { CopyIcon } from "./CopyIcon";
import ReactMarkdown, { type Components, type Options } from "react-markdown";
import remarkGfm from "remark-gfm";
import rehypeRaw from "rehype-raw";
import rehypeSanitize, { defaultSchema } from "rehype-sanitize";
import type { Root } from "mdast";
import { createLowlight, common } from "lowlight";
import { toJsxRuntime } from "hast-util-to-jsx-runtime";
import { Fragment, jsx, jsxs } from "react/jsx-runtime";
import { openLink } from "./util";
import { ZoomImage } from "./images";
import { MermaidDiagram } from "./mermaid";
import { SendToSlackButton } from "./slack/SendToSlack";

// Files and transcripts keep raw HTML as text (react-markdown's default without rehype-raw). A pull
// request description renders its HTML through rehype-sanitize's GitHub allow-list. An image shows
// as its alt text so nothing remote loads (a description's images: see PrImage), and only http(s) links do anything, opening
// in the default browser instead of the app window.
const MD_PLUGINS = [remarkGfm];
const MD_HTML_PLUGINS = [rehypeRaw, rehypeSanitize];
// A pull request document's changes (src/diff/documentParts.ts) also keep the classes that mark added and removed parts.
const CHANGE_CLASSES = ["className", "document-added", "document-removed"];
const MD_CHANGES_HTML_PLUGINS = [
  rehypeRaw,
  [rehypeSanitize, { ...defaultSchema, attributes: { ...defaultSchema.attributes, ins: [CHANGE_CLASSES], del: [CHANGE_CLASSES], tr: [CHANGE_CLASSES], li: [[...CHANGE_CLASSES, "task-list-item"]] } }],
] as Options["rehypePlugins"];

// Syntax colouring as a tree turned into React elements, so no HTML string is ever injected.
const lowlight = createLowlight(common);
const highlight = (lang: string, code: string): ReactNode =>
  toJsxRuntime(lowlight.highlight(lang, code), { Fragment, jsx, jsxs });

const MD_COMPONENTS: Components = {
  code: ({ className, children }) => {
    const lang = /language-(\S+)/.exec(className ?? "")?.[1];
    return (
      <code className={className}>
        {lang && typeof children === "string" && lowlight.registered(lang) ? highlight(lang, children) : children}
      </code>
    );
  },
  // A code block gets its own copy buttons, holding only its code, and a Send to Slack button in a Slack thread
  // Claude's log; a ```mermaid block is drawn as its diagram.
  pre: ({ node, children }) => {
    const code = node?.children[0];
    const element = code?.type === "element" ? code : undefined;
    const text = (element?.children[0]?.type === "text" ? element.children[0].value : "").replace(/\n$/, "");
    const mermaid = ([element?.properties.className].flat() as unknown[]).includes("language-mermaid");
    return <CopyBox text={text} sendable={!mermaid}>{mermaid ? <MermaidDiagram source={text} /> : <pre>{children}</pre>}</CopyBox>;
  },
  img: ({ alt }) => <>{alt}</>,
  a: ({ href, children }) =>
    /^https?:\/\//.test(href ?? "") ? (
      <a href={href} onClick={(e) => (e.preventDefault(), openLink(href!, e.metaKey))}>{children}</a>
    ) : (
      <>{children}</>
    ),
};

// Images fetched from GitHub through the Mac, by `key`, kept for the life of the page so a refresh or a return to the
// pull request shows them at once; a failure is forgotten, so the next view asks again.
const fetchedImages = new Map<string, { image: Promise<string>; url?: string }>();

// The image `fetch` gives as a `data:` URL, or why it could not; nothing is fetched while `key` is null.
function useFetchedImage(key: string | null, fetch: () => Promise<string>) {
  const [shown, setShown] = useState<{ url?: string; error?: string }>(() => ({ url: key === null ? undefined : fetchedImages.get(key)?.url }));
  useEffect(() => {
    if (key === null) return;
    let entry = fetchedImages.get(key);
    if (!entry) {
      const e: { image: Promise<string>; url?: string } = { image: fetch() };
      e.image.then((url) => (e.url = url), () => fetchedImages.delete(key));
      fetchedImages.set(key, (entry = e));
    }
    let live = true;
    entry.image.then((url) => live && setShown({ url }), (e) => live && setShown({ error: String(e) }));
    return () => void (live = false);
  }, [key]);
  return shown;
}

// An image in a pull request description. The Mac fetches it with `gh` (src-tauri/src/git.rs `pull_request_image`)
// and refuses anything but an image file in this repository, so the page never loads a remote address itself.
function PrImage({ cwd, src, alt }: { cwd: string; src?: string; alt?: string }) {
  const shown = useFetchedImage(src ? `link\n${cwd}\n${src}` : null, () => invoke<string>("pull_request_image", { cwd, url: src }));
  if (shown.url) return <ZoomImage src={shown.url} alt={alt} loading="lazy" />;
  if (!shown.error) return <>{alt}</>;
  return (
    <>
      {src?.startsWith("https://") ? <a href={src} onClick={(e) => (e.preventDefault(), invoke("open_url", { url: src }))}>{alt || src}</a> : alt}
      <span className="muted"> (image not shown: {shown.error})</span>
    </>
  );
}

// A file of the repository in `cwd`: its path at a commit or branch.
type RepoFile = { reference: string; path: string };

// An image file of the repository in `cwd`, fetched from GitHub by the Mac (src-tauri/src/git.rs `pull_request_file_image`).
function RepoImage({ cwd, reference, path, alt }: RepoFile & { cwd: string; alt?: string }) {
  const shown = useFetchedImage(`file\n${cwd}\n${reference}\n${path}`, () => invoke<string>("pull_request_file_image", { cwd, reference, path }));
  if (shown.url) return <ZoomImage src={shown.url} alt={alt} loading="lazy" />;
  return (
    <>
      {alt}
      {shown.error && <span className="muted"> (image not shown: {shown.error})</span>}
    </>
  );
}

// The repository path an image link in the Markdown file at `file` names: relative to the file's folder, or to the
// repository's root after a leading `/`. Null for a link with a scheme (`https:`, `data:`) or starting `//`, and for one
// that climbs out of the repository.
function repoImagePath(file: string, src: string): string | null {
  if (/^([a-z][a-z\d+.-]*:|\/\/)/i.test(src)) return null;
  let link: string;
  try {
    link = decodeURI(src.split(/[?#]/)[0]);
  } catch {
    return null;
  }
  const parts = link.startsWith("/") ? [] : file.split("/").slice(0, -1);
  for (const seg of link.split("/")) {
    if (seg === "..") {
      if (parts.pop() === undefined) return null;
    } else if (seg && seg !== ".") parts.push(seg);
  }
  return parts.join("/") || null;
}

// A sent message's images: Claude Code records each pasted one as `[Image: source: <path>]`, and a queue worker's
// prompt lists them under IMAGES_HEADING as `- <path>`. A file name in Harness's attachments folder counts, as does one
// in the images folder of a GitHub run, where the runner keeps the copies it is sent (github-runner/images.js), and so
// does an image Claude Code saved in its own temporary folder (`/private/tmp/claude-<uid>/…/images/<n>.png`), kept
// whole as an absolute path. When Claude Code scales an image down, the `[Image: source: …]` line carries resize
// notes after the path (`, original 2816x1376, displayed at 2576x1259. …`); they are dropped with the line.
const IMAGES_HEADING = "Images that come with it; Read each one:";
const ATTACHMENT_LINE = /^(?:- |\[Image: source: )?\/.*\/(?:dev\.harness\.desktop\/attachments|harness-run-[\w-]+\/images)\/([\w-]+\.(?:png|jpg|gif|webp))(?:,[^\]]*\]|\]?)$/;
const CLAUDE_IMAGE_LINE = /^\[Image: source: (\/(?:private\/)?tmp\/claude-\d+\/.*\/images\/[\w-]+\.(?:png|jpg|gif|webp))(?:,[^\]]*)?\]$/;
const splitImages = (text: string) => {
  const images: string[] = [];
  const rest = text.split("\n").filter((l) => {
    const image = ATTACHMENT_LINE.exec(l.trim())?.[1] ?? CLAUDE_IMAGE_LINE.exec(l.trim())?.[1];
    if (image) images.push(image);
    return !image;
  });
  const out = rest.join("\n");
  return { text: (images.length ? out.replace(IMAGES_HEADING, "") : out).trim(), images };
};

// Images by file name or path, kept for the life of the page; a failure is forgotten, so the next view asks again.
const attachmentImages = new Map<string, Promise<string>>();

// One image sent with a message (a `splitImages` entry), read back from the Mac: a file name from the attachments folder
// (src-tauri/src/attachments.rs `read`), or a path in Claude Code's temporary folder (`read_claude_image`).
function AttachmentImage({ source }: { source: string }) {
  const load = () => (source.startsWith("/") ? invoke<string>("read_claude_image", { path: source }) : invoke<string>("read_attachment", { name: source }));
  return <LoadedImage cacheKey={source} load={load} alt="Sent image" />;
}

// An image whose data: URL `load` fetches once for `cacheKey`, shown in the chat's image style, or why it is not shown.
function LoadedImage({ cacheKey, load, alt }: { cacheKey: string; load: () => Promise<string>; alt: string }) {
  const [shown, setShown] = useState<{ url?: string; error?: string }>({});
  useEffect(() => {
    let image = attachmentImages.get(cacheKey);
    if (!image) {
      image = load();
      image.catch(() => attachmentImages.delete(cacheKey));
      attachmentImages.set(cacheKey, image);
    }
    let live = true;
    image.then((url) => live && setShown({ url }), (e) => live && setShown({ error: String(e) }));
    return () => void (live = false);
  }, [cacheKey]);
  if (shown.url) return <ZoomImage className="log-image" src={shown.url} alt={alt} />;
  return <span className="muted">{shown.error ? `Image not shown: ${shown.error}` : "Image"}</span>;
}

// What ReactMarkdown parses: `text`, or for a parse tree that is already built, nothing, with a plugin that gives the tree.
const chooseMarkdownSource = (text: string, tree: Root | undefined) => (tree ? { remarkPlugins: [() => () => tree], source: "" } : { remarkPlugins: MD_PLUGINS, source: text });

// The HTML plugins: none without `html`, and for a document's changes a sanitiser that keeps their classes.
const chooseRehypePlugins = (html: boolean | undefined, tree: Root | undefined) => (html ? (tree ? MD_CHANGES_HTML_PLUGINS : MD_HTML_PLUGINS) : undefined);

// `cwd`: the repository of the pull request whose description or file this is; only then are images shown. `file`: the
// repository file this text is, so its relative image links show the repository's images at the same commit. `tree`: a
// parse tree to render in place of `text`'s, built from parts of two versions of a file (src/diff/documentParts.ts).
function Markdown({ text, html, cwd, file, tree }: { text: string; html?: boolean; cwd?: string; file?: RepoFile; tree?: Root }) {
  const components = useMemo<Components>(() => {
    if (!cwd) return MD_COMPONENTS;
    const img: Components["img"] = ({ src, alt }) => {
      const link = typeof src === "string" ? src : undefined;
      const path = file && link ? repoImagePath(file.path, link) : null;
      return file && path ? <RepoImage cwd={cwd} reference={file.reference} path={path} alt={alt} /> : <PrImage cwd={cwd} src={link} alt={alt} />;
    };
    return { ...MD_COMPONENTS, img };
  }, [cwd, file?.reference, file?.path]);
  const { remarkPlugins, source } = useMemo(() => chooseMarkdownSource(text, tree), [text, tree]);
  return (
    <div className="md">
      <ReactMarkdown remarkPlugins={remarkPlugins} rehypePlugins={chooseRehypePlugins(html, tree)} components={components}>{source}</ReactMarkdown>
    </div>
  );
}

// Copies one transcript entry or code block (its .copy-box parent); the icon turns to a tick for a second.
function CopyButton({ text, pos }: { text: string; pos: "top" | "bottom" }) {
  const [done, setDone] = useState(false);
  return (
    <button
      className={`log-copy ${pos}`}
      aria-label={done ? "Copied" : "Copy"}
      title={done ? "Copied" : "Copy"}
      onClick={async (ev) => {
        if (!(await copyText(text, ev.currentTarget.parentElement!))) return;
        setDone(true);
        setTimeout(() => setDone(false), 1000);
      }}
    >
      <CopyIcon done={done} />
    </button>
  );
}

// A box at least this tall (px) gets a second copy button at its bottom; a shorter one has them too close together.
const TALL_BOX_PX = 120;

// One transcript entry or code block with its copy buttons; `tall` follows the rendered height, which changes as the entry grows or the pane resizes.
// `sendable`: a block of Claude's that gets a Send to Slack button in a Slack thread Claude's log.
function CopyBox({ text, sendable = false, children }: { text?: string | null; sendable?: boolean; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const el = ref.current!;
    const ro = new ResizeObserver(() => el.classList.toggle("tall", el.offsetHeight >= TALL_BOX_PX));
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return (
    <div className="copy-box" ref={ref}>
      {text != null && <CopyButton text={text} pos="top" />}
      {text != null && <CopyButton text={text} pos="bottom" />}
      {children}
      {sendable && text && <SendToSlackButton text={text} />}
    </div>
  );
}

export { AttachmentImage, CopyBox, highlight, LoadedImage, lowlight, Markdown, RepoImage, repoImagePath, splitImages };
