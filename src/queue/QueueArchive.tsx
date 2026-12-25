import { useEffect, useRef, useState } from "react";
import { autoScrollBehavior } from "../util/motion";
import { invoke } from "../transport";
import { type ArchivedItem, type ArchiveTarget } from "../util";
import type { OpenArchived } from "../metrics";
import { ArchivedRow } from "./ArchivedRow";
import { type RowContext } from "./rowContext";
import { useFollowedState } from "../follow/screenStates";

// Archived items by group, in the order of each group's newest item; the group's first item leads it. The archive
// loads a page at a time, so a group can be split across two pages; the groups are rebuilt from every row loaded so
// far, so its items join it once the next page arrives.
function archiveGroups(items: ArchivedItem[]) {
  const groups = new Map<number, ArchivedItem[]>();
  for (const i of items) {
    const g = i.group_id ?? i.id;
    groups.set(g, [...(groups.get(g) ?? []), i]);
  }
  return [...groups.values()].map((g) => g.sort((a, b) => a.id - b.id));
}

// How many archived items the archive loads at a time.
const ARCHIVE_PAGE = 100;

// The project's archived items and conversations, newest first, each laid out as a live item, the items a group spawned
// under its first; a page at a time, the next loaded when the list's end scrolls into view; narrowed to the titles
// that contain the search box's text. A link to one opens it in the middle pane.
export function QueueArchive({ project, target, deleted, onTargetShown, openId, onOpenArchived, env }: { project: string; target: ArchiveTarget | null; deleted: boolean; onTargetShown: () => void; openId: number | null; onOpenArchived: (o: OpenArchived) => void; env: RowContext }) {
  const [items, setItems] = useState<ArchivedItem[] | null>(null);
  const [hasMore, setHasMore] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [query, setQuery] = useFollowedState(`archive-search:${project}`, "");
  const [search, setSearch] = useState("");
  const list = useRef<HTMLOListElement>(null);
  const end = useRef<HTMLLIElement>(null);
  // Bumped when the list starts over, so a page asked for before then is dropped; `busy` while a page is loading.
  const generation = useRef(0);
  const busy = useRef(false);
  const shown = useRef<string | null>(null);
  const groups = items ? archiveGroups(items) : [];
  useEffect(() => {
    const id = setTimeout(() => setSearch(query.trim()), 200);
    return () => clearTimeout(id);
  }, [query]);
  // A link to an item the search would hide clears the search.
  useEffect(() => void (target && (setQuery(""), setSearch(""))), [target]);
  const load = (offset: number, untilId: number | null) => {
    if (offset === 0) generation.current++;
    else if (busy.current) return;
    const g = generation.current;
    busy.current = true;
    invoke<ArchivedItem[]>("list_archived_queue", { project, deleted, search: search || null, offset, limit: ARCHIVE_PAGE, untilId }).then(
      (r) => {
        if (g !== generation.current) return;
        busy.current = false;
        setItems((old) => (offset === 0 ? r : [...(old ?? []), ...r]));
        setHasMore(r.length >= ARCHIVE_PAGE);
        setError(null);
      },
      (e) => {
        if (g !== generation.current) return;
        busy.current = false;
        setError(String(e));
      },
    );
  };
  // Starts over when the project, the discarded toggle or the search changes, and loads down to a linked item that is
  // not loaded yet.
  const key = `${project}\n${deleted}\n${search}`;
  useEffect(() => {
    const missing = target && !items?.some((i) => i.id === target.id);
    if (shown.current === key && !missing) return;
    shown.current = key;
    load(0, target?.id ?? null);
  }, [key, target]);
  useEffect(() => {
    const sentinel = end.current;
    if (!sentinel || !hasMore || typeof IntersectionObserver === "undefined") return;
    // The viewport as root: an intersection is clipped by every scrolling ancestor, whichever of them scrolls.
    const seen = new IntersectionObserver((e) => e.some((x) => x.isIntersecting) && load(items?.length ?? 0, null));
    seen.observe(sentinel);
    return () => seen.disconnect();
  }, [items, hasMore]);
  useEffect(() => {
    const row = target && list.current?.querySelector<HTMLElement>(`[data-id="${target.id}"]`);
    const group = target && groups.find((g) => g.some((i) => i.id === target.id));
    if (!row || !group) return;
    const item = group.find((i) => i.id === target.id)!;
    onOpenArchived({ item, group: group[0] === item ? group.length : 1 });
    // Scroll once the archive has finished opening, so the row is centred where it comes to rest.
    const opening = (row.closest(".queue")?.getAnimations({ subtree: true }) ?? []).filter((a) => a instanceof CSSTransition);
    Promise.allSettled(opening.map((a) => a.finished)).then(() => row.scrollIntoView({ block: "center", behavior: autoScrollBehavior() }));
    onTargetShown();
  }, [items, target]);
  const row = (i: ArchivedItem, group: number) => <ArchivedRow item={i} group={group} open={openId === i.id} onOpen={onOpenArchived} env={env} />;
  return (
    <>
      {error && (
        <p className="error" role="alert">
          {error}
        </p>
      )}
      <input type="search" className="queue-archive-search" placeholder="Search titles" aria-label="Search archived titles" value={query} onChange={(e) => setQuery(e.target.value)} />
      {items?.length === 0 && <p className="muted queue-empty">{search ? "No titles match." : "Nothing archived yet."}</p>}
      <ol className="list" ref={list}>
        {groups.map(([head, ...rest]) => (
          <li key={head.id} className="queue-archive-item">
            {row(head, rest.length + 1)}
            {rest.length > 0 && (
              <ol className="list queue-archive-spawned">
                {rest.map((i) => (
                  <li key={i.id} className="queue-archive-item">
                    {row(i, 1)}
                  </li>
                ))}
              </ol>
            )}
          </li>
        ))}
        {hasMore && <li ref={end} className="queue-archive-more" aria-hidden="true" />}
      </ol>
    </>
  );
}
