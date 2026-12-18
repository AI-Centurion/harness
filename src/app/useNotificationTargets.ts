import { CHAT_VIEW_EVENT, type ChatView } from "../chat";
import { type Dispatch, type MutableRefObject, type SetStateAction, useEffect, useRef, useState } from "react";
import { invoke, isRemote } from "../transport";
import { AGENT_LINK_EVENT, type AgentLink, type ArchivedItem, type ArchiveTarget, phoneLayout, PR_LINK, PR_LINK_EVENT, type Project, QUEUE_LINK, QUEUE_LINK_EVENT, type QueueItem, type Row, type View } from "../util";

// What a tapped phone notification is about (public/sw.js): "project=…", plus "pr=…&repo=owner/name" for a pull
// request or "item=…" for the queue worker that asked; in the address of a page it opened, or in a message to a page
// already open. Kept in this tab's session storage until App applies it, so the reload the phone does on coming back
// from the background does not lose it.
// Input from outside the page: App only compares it with what it has loaded.
const TARGET_KEY = "notification-target";
const TARGET_EVENT = "harness-notification-target";
function keepTarget(open: string) {
  try {
    sessionStorage.setItem(TARGET_KEY, open);
  } catch {}
  dispatchEvent(new Event(TARGET_EVENT));
}
const readTarget = () => {
  try {
    return sessionStorage.getItem(TARGET_KEY);
  } catch {
    return null;
  }
};
if (new URLSearchParams(location.hash.slice(1)).has("project")) {
  keepTarget(location.hash.slice(1));
  history.replaceState(history.state, "", location.pathname + location.search);
}
// At module load, before the page finishes loading, so a message sent while it reloads is not missed.
navigator.serviceWorker?.addEventListener("message", (e) => typeof e.data?.open === "string" && keepTarget(e.data.open));

export function useNotificationTargets({ projectsLoaded, active, selected, selectedId, view, allQueue, projectRows, viewLoading, briefNext, navNow, restoreView, setSelectedId, setView, setBriefId, setShowBrief, setAssistantShown, setArchiveTarget, openQueue, closeQueue }: {
  projectsLoaded: boolean;
  active: Project[];
  selected: Project | undefined;
  selectedId: string | null;
  view: View | null;
  allQueue: QueueItem[];
  projectRows: (p: Project) => Row[];
  viewLoading: MutableRefObject<string | null>;
  briefNext: MutableRefObject<number | null>;
  navNow: MutableRefObject<boolean>;
  restoreView: (id: string) => void;
  setSelectedId: Dispatch<SetStateAction<string | null>>;
  setView: Dispatch<SetStateAction<View | null>>;
  setBriefId: Dispatch<SetStateAction<number | null>>;
  setShowBrief: Dispatch<SetStateAction<boolean>>;
  setAssistantShown: Dispatch<SetStateAction<boolean>>;
  setArchiveTarget: Dispatch<SetStateAction<ArchiveTarget | null>>;
  openQueue: () => void;
  closeQueue: () => void;
}) {
  // A tapped notification's target, once the projects have loaded: its project's queue, the pull request in the
  // project's checkout of its repository, or the queue worker that asked; only the project when that is not found,
  // nothing when the project is not.
  const [target, setTarget] = useState(readTarget);
  useEffect(() => {
    const changed = () => setTarget(readTarget());
    addEventListener(TARGET_EVENT, changed);
    return () => removeEventListener(TARGET_EVENT, changed);
  }, []);
  useEffect(() => {
    if (!target || !projectsLoaded) return;
    setTarget(null);
    const t = new URLSearchParams(target);
    const p = active.find((p) => p.id === t.get("project"));
    const pr = Number(t.get("pr"));
    const repo = t.get("repo") ?? "";
    const item = Number(t.get("item"));
    (async () => {
      if (p) {
        const cwd =
          Number.isSafeInteger(pr) && pr > 0 && /^[\w.-]+\/[\w.-]+$/.test(repo)
            ? await invoke<string | null>("checkout_folder", { paths: p.project_contexts.map((f) => f.path), repo }).catch(() => null)
            : null;
        setSelectedId(p.id);
        if (Number.isSafeInteger(item) && item > 0) {
          // The worker's own terminal: the project's last view may be an agent with none to answer in. A view
          // still being restored would close it, so that restore is dropped.
          viewLoading.current = null;
          briefNext.current = item;
          setBriefId(item);
          setShowBrief(false);
          setView(null);
        } else {
          setView(cwd ? { session: "project", pr, cwd } : null);
          restoreView(p.id);
        }
        setAssistantShown(false);
        if (navNow.current) history.back();
      }
      // Not one that came in meanwhile.
      try {
        if (readTarget() === target) sessionStorage.removeItem(TARGET_KEY);
      } catch {}
    })();
  }, [target, projectsLoaded]);
  // One terminal per tmux session behind a row, opened as soon as it appears.
  const terminals = [...new Set(active.flatMap((p) => projectRows(p).flatMap((r) => (r.tmux ? [r.tmux] : []))))];
  const viewRow = selected && view ? projectRows(selected).find((r) => r.key === view.session) : undefined;
  const viewSession = viewRow?.session;
  // Opens item `id` of `project` in the middle pane: its brief, or with `brief` false its agent.
  function openItem(id: number, project: string, brief: boolean) {
    setShowBrief(brief);
    if (project === selectedId) setBriefId(id);
    else {
      briefNext.current = id;
      setSelectedId(project);
      setView(null);
    }
  }
  // An agent link (openAgent) opens the item's agent; its `project` stands in while the queue has not listed the item.
  function openAgentLink({ item, project }: AgentLink) {
    const home = allQueue.find((i) => i.id === item)?.project_id ?? project;
    if (home) openItem(item, home, false);
  }
  // A link clicked in the shown terminal: a GitHub pull request opens in the pull request view when a folder of the
  // terminal's row, or else of its project, is a checkout of that repository; a queue item link opens the item's brief
  // in its project, nothing when the item is gone; anything else opens in the browser.
  function openQueueLink(url: string) {
    if (!url.startsWith(QUEUE_LINK)) return false;
    const id = url.slice(QUEUE_LINK.length).replace(/[/?#].*/, "");
    const item = allQueue.find((i) => String(i.id) === id);
    if (!item) {
      void openArchived(Number(id));
      return true;
    }
    openItem(item.id, item.project_id, true);
    return true;
  }
  // An item not in any live queue: its project's archive, opened on it; nothing when no project has it. The selected
  // project is searched first, since the page does not know which project an archived item belongs to. Each project's
  // archive is read down to the item, or only its newest item when the item is not in it.
  async function openArchived(id: number) {
    if (!Number.isSafeInteger(id)) return;
    const order = [...active].sort((a, b) => Number(b.id === selectedId) - Number(a.id === selectedId));
    for (const p of order) {
      const found = (await invoke<ArchivedItem[]>("list_archived_queue", { project: p.id, deleted: true, search: null, offset: 0, limit: 1, untilId: id }).catch(() => [])).find((i) => i.id === id);
      if (!found) continue;
      setArchiveTarget({ id, deleted: !!found.deleted });
      if (p.id !== selectedId) {
        setSelectedId(p.id);
        setView(null);
      }
      if (phoneLayout.matches) openQueue();
      return;
    }
  }
  // A GitHub pull request link opens in the pull request view: in the shown row when a folder of the row, or else of
  // its project, is a checkout of the repository; else in the project row of the first project with such a folder, the
  // open project first. With no such folder, or on the phone, or for any other link, it opens in the browser.
  async function openPrLink(url: string) {
    const pr = url.match(PR_LINK);
    if (pr && !isRemote) {
      const number = Number(pr[2]);
      const checkout = (paths: string[]) => invoke<string | null>("checkout_folder", { paths, repo: pr[1] }).catch(() => null);
      if (selected && viewRow) {
        const cwd = await checkout([...viewRow.cwds, ...selected.project_contexts.map((f) => f.path)]);
        if (cwd) return setView({ session: viewRow.key, pr: number, cwd });
      }
      const order = [...active].sort((a, b) => Number(b.id === selectedId) - Number(a.id === selectedId));
      for (const p of order) {
        const cwd = await checkout(p.project_contexts.map((f) => f.path));
        if (!cwd) continue;
        if (p.id !== selectedId) setSelectedId(p.id);
        setView({ session: "project", pr: number, cwd });
        return closeQueue();
      }
    }
    invoke("open_url", { url }).catch(() => {});
  }
  // A pane the chat's Claude opened for everyone in the chat (set_view in tools/chat.rs): a task or archived task by
  // its number, a project's page or metrics by its id, or a pull request as "<repository folder>#<number>", shown in
  // the project that has that folder, else in the one shown. A project this window does not have opens nothing.
  function followChatView({ kind, key }: ChatView) {
    if (kind === "brief" || kind === "archived") return void openQueueLink(QUEUE_LINK + key);
    if (kind === "pr") {
      const at = key.lastIndexOf("#");
      const cwd = key.slice(0, at);
      const inside = (f: { path: string }) => cwd === f.path || cwd.startsWith(f.path + "/");
      const p = active.find((p) => p.project_contexts.some(inside)) ?? selected;
      if (!p) return;
      setSelectedId(p.id);
      setView({ session: "project", pr: Number(key.slice(at + 1)), cwd });
      return closeQueue();
    }
    if (!active.some((p) => p.id === key)) return;
    setSelectedId(key);
    setView(kind === "metrics" ? { session: "project", metrics: true } : null);
  }
  // Queue item and pull request links clicked outside App (markdown, the queue, the setup terminal), through openLink,
  // and the chat's views.
  const queueLink = useRef(openQueueLink);
  queueLink.current = openQueueLink;
  const agentLink = useRef(openAgentLink);
  agentLink.current = openAgentLink;
  const prLink = useRef(openPrLink);
  prLink.current = openPrLink;
  const chatView = useRef(followChatView);
  chatView.current = followChatView;
  useEffect(() => {
    const viewChanged = (e: Event) => chatView.current((e as CustomEvent<ChatView>).detail);
    const queueClicked = (e: Event) => queueLink.current((e as CustomEvent<string>).detail);
    const agentClicked = (e: Event) => agentLink.current((e as CustomEvent<AgentLink>).detail);
    const prClicked = (e: Event) => void prLink.current((e as CustomEvent<string>).detail);
    addEventListener(QUEUE_LINK_EVENT, queueClicked);
    addEventListener(AGENT_LINK_EVENT, agentClicked);
    addEventListener(PR_LINK_EVENT, prClicked);
    addEventListener(CHAT_VIEW_EVENT, viewChanged);
    return () => {
      removeEventListener(CHAT_VIEW_EVENT, viewChanged);
      removeEventListener(QUEUE_LINK_EVENT, queueClicked);
      removeEventListener(AGENT_LINK_EVENT, agentClicked);
      removeEventListener(PR_LINK_EVENT, prClicked);
    };
  }, []);
  function openTerminalLink(url: string) {
    if (!openQueueLink(url)) void openPrLink(url);
  }
  return { terminals, viewRow, viewSession, openTerminalLink };
}
