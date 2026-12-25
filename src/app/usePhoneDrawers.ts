import { useEffect, useRef, useState } from "react";
import { phoneLayout, SIDEBAR_BREAKS, type View } from "../util";
import type { Open } from "./useQueueState";
import { useFollowedValue } from "../follow/screenStates";
import { isFollowing, useIsFollowing } from "../follow/session";
import { type MainPage, readPage, samePage } from "./mainPage";

// Page changes this close after a recorded one, such as the brief a project change closes, amend its entry.
const SETTLE_MS = 200;

// Up to this width (see styles.css) the queue is a drawer from the right, opened from the main area's top bar.
export const queueLayout = matchMedia("(max-width: 1100px)");

export function usePhoneDrawers({ saved, wasOpen, selectedId }: { saved: { view: View | null }; wasOpen: Open; selectedId: string | null }) {
  // The phone layout's drawer. Opening it pushes a history entry, so the phone's Back pops it and closing pops it too.
  // It starts open when there is no session to show, so the phone does not open on an empty screen.
  const [navOpen, setNavOpen] = useState(() => phoneLayout.matches && !saved.view);
  const contextId = selectedId;
  const sidebarRef = useRef<HTMLElement>(null);
  const navButtonRef = useRef<HTMLButtonElement>(null);
  const navWasOpen = useRef(false);
  // Each page shown is a history entry { i, page, nav?, queue? }, so Back and Cmd+[ show the one before.
  // i is the entry's place in the stack, telling a step back from a step forward.
  // usePageHistory keeps pageNow current and sets showPage, as App has the page's brief and archived item only later.
  const pageNow = useRef<MainPage>(readPage({}));
  const showPage = useRef<(page: MainPage) => void>(() => {});
  const amendUntil = useRef(0);
  const navNow = useRef(navOpen);
  navNow.current = navOpen;
  // The queue drawer of narrow windows, from the right; a history entry like the sidebar drawer's, so Back closes it.
  const [queueOpen, setQueueOpen] = useState(() => wasOpen.queue && queueLayout.matches);
  const [queueAdded, setQueueAdded] = useState(0);
  // Desktop widths of the sidebar and the queue, dragged by their edges; a queue dragged under QUEUE_BREAKS.hide, or a sidebar under SIDEBAR_BREAKS.hide, closes (width 0).
  const [sidebarWidth, setSidebarWidth] = useState(() => Number(localStorage.getItem("sidebarWidth") ?? SIDEBAR_BREAKS.min));
  const [queueWidth, setQueueWidth] = useState(() => Number(localStorage.getItem("queueWidth") ?? 500));
  useEffect(() => localStorage.setItem("sidebarWidth", String(sidebarWidth)), [sidebarWidth]);
  useEffect(() => localStorage.setItem("queueWidth", String(queueWidth)), [queueWidth]);
  const queueNow = useRef(queueOpen);
  queueNow.current = queueOpen;
  const entry = useRef(0);
  const undoing = useRef(false);
  // A selection cleared (its project archived or deleted) replaces the entry, so Back does not return to a gone project.
  const recordPage = () => {
    const page = pageNow.current;
    if (page.project === null || performance.now() < amendUntil.current) history.replaceState({ ...history.state, page }, "");
    else history.pushState({ i: ++entry.current, page }, "");
    amendPage();
  };
  // The next page changes amend the current entry: they settle what was just shown, or fill in a view on their own.
  const amendPage = () => void (amendUntil.current = performance.now() + SETTLE_MS);
  // A page chosen in a drawer is recorded when the drawer's entry has gone.
  const recordAfterDrawer = (s: { page?: MainPage } | null) => {
    if (s?.page && !samePage(s.page, pageNow.current)) recordPage();
  };
  useEffect(() => {
    const page = pageNow.current;
    // The saved selection wins over the entry's own page after a reload; they differ only if the selection changed meanwhile.
    // Not again when the drawer's entry is already there: after a reload, or React's second development mount.
    const nav = navOpen && history.state?.nav;
    // The same for a queue drawer put back open: Back closes it, also after a restart, when its entry is not there.
    const queue = queueOpen && history.state?.queue;
    entry.current = history.state?.i ?? 0;
    history.replaceState({ i: entry.current, page, ...(nav && { nav }), ...(queue && { queue }) }, "");
    if (navOpen && !nav) history.pushState({ i: ++entry.current, page, nav: true }, "");
    if (queueOpen && !queue) history.pushState({ i: ++entry.current, page, queue: true }, "");
    const back = (e: PopStateEvent) => {
      const s = e.state;
      if (undoing.current) return void (undoing.current = false);
      // Back with a dialog or a menu open closes it as Escape would and steps forward again, so the page behind stays.
      const shut = document.querySelector("dialog[open]:not([data-followed])") ?? document.querySelector('[role="menu"]');
      if (shut && typeof s?.i === "number" && s.i !== entry.current) {
        undoing.current = true;
        history.go(entry.current - s.i);
        if (!(shut instanceof HTMLDialogElement)) shut.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape", bubbles: true, cancelable: true }));
        else if (shut.dispatchEvent(new Event("cancel", { cancelable: true }))) shut.close();
        return;
      }
      entry.current = s?.i ?? 0;
      if (queueNow.current) {
        queueNow.current = false;
        setQueueOpen(false);
        return recordAfterDrawer(s);
      }
      if (navNow.current) {
        // The drawer's entry is gone (Back, the backdrop, or a row chosen in it): a new page takes its place.
        navNow.current = false;
        setNavOpen(false);
        return recordAfterDrawer(s);
      }
      setNavOpen(!!s?.nav);
      // A page whose project or session has gone shows what a stale saved selection shows: the "Select…" placeholder.
      // While following, the page is the presenter's.
      if (s?.page && !isFollowing()) {
        amendPage();
        showPage.current(readPage(s.page));
      }
    };
    window.addEventListener("popstate", back);
    return () => window.removeEventListener("popstate", back);
  }, []);
  // Called by usePageHistory once pageNow holds a changed page.
  const pageChanged = () => {
    const page = pageNow.current;
    // While a drawer is open its entry is on top; the change is recorded when the drawer closes (see above).
    if (navNow.current || queueNow.current || !history.state || samePage(history.state.page, page)) return;
    // The pages a presenter goes through are not steps for this person's Back.
    if (isFollowing()) return history.replaceState({ ...history.state, page }, "");
    recordPage();
  };
  // Cmd+[ and Cmd+]: not past the first entry, which would leave the app, nor while following or in a dialog.
  const canStep = () => !isFollowing() && !document.querySelector("dialog[open]");
  const goBack = () => entry.current > 0 && canStep() && history.back();
  const goForward = () => canStep() && history.forward();
  useEffect(() => {
    if (navOpen) sidebarRef.current?.focus();
    else if (navWasOpen.current) navButtonRef.current?.focus();
    navWasOpen.current = navOpen;
  }, [navOpen]);
  const openNav = () => {
    if (!phoneLayout.matches || navOpen) return;
    history.pushState({ i: ++entry.current, page: pageNow.current, nav: true }, "");
    setNavOpen(true);
  };
  const closeNav = () => {
    if (navOpen) history.back();
  };
  const openQueue = () => {
    if (queueOpen) return;
    history.pushState({ i: ++entry.current, page: pageNow.current, queue: true }, "");
    setQueueOpen(true);
  };
  const closeQueue = () => {
    if (queueOpen) history.back();
  };
  useEffect(() => {
    if (queueOpen) document.getElementById("queue")?.focus();
  }, [queueOpen]);
  useEffect(() => {
    if (!queueOpen) return;
    // The window grown past the drawer's width puts the queue back in the layout: close the drawer and its entry.
    const grown = () => queueLayout.matches || history.back();
    // Capture, so an open dialog or menu is still in the page and takes Escape for itself.
    const escape = (e: globalThis.KeyboardEvent) =>
      e.key === "Escape" && !document.querySelector('dialog[open], [role="menu"]') && history.back();
    queueLayout.addEventListener("change", grown);
    window.addEventListener("keydown", escape, true);
    return () => (queueLayout.removeEventListener("change", grown), window.removeEventListener("keydown", escape, true));
  }, [queueOpen]);
  // A follower's drawers are open as the presenter's are, on windows narrow enough to have them.
  const navShown = useFollowedValue("sidebar-drawer", navOpen, { ownerOnly: true }) && (navOpen || phoneLayout.matches);
  const queueShown = useFollowedValue("queue-drawer", queueOpen) && (queueOpen || queueLayout.matches);
  const following = useIsFollowing();
  useEffect(() => {
    if (following && (navOpen || queueOpen)) history.back();
  }, [following, navOpen, queueOpen]);
  return { navOpen: navShown, contextId, sidebarRef, navButtonRef, navNow, queueOpen: queueShown, queueAdded, setQueueAdded, sidebarWidth, setSidebarWidth, queueWidth, setQueueWidth, openNav, closeNav, openQueue, closeQueue, pageHistory: { pageNow, showPage, pageChanged, amendPage }, goBack, goForward };
}
