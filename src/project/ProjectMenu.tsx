import { useLayoutEffect, useRef, type KeyboardEvent, type RefObject } from "react";
import { MenuBackdrop } from "./MenuBackdrop";
import { MenuAction } from "./MenuAction";

// Arrow keys, Home and End move focus through the menu's items, wrapping at the ends; Escape calls `onEscape`. Other
// keys pass through.
function moveMenuFocus(e: KeyboardEvent, menu: HTMLDivElement, onEscape: () => void) {
  const items = [...menu.querySelectorAll("button")];
  const i = items.indexOf(document.activeElement as HTMLButtonElement);
  const move: Record<string, number> = {
    ArrowDown: (i + 1) % items.length,
    ArrowUp: (i - 1 + items.length) % items.length,
    Home: 0,
    End: items.length - 1,
  };
  if (e.key in move) items[move[e.key]].focus();
  else if (e.key === "Escape") onEscape();
  else return;
  e.preventDefault();
  e.stopPropagation();
}

// A project's actions menu, fixed to the right of the sidebar at the row's top: the sidebar's list scrolls and so
// clips. It is placed once on opening; scrolling the sidebar or resizing the window closes it. A backdrop takes every
// click outside it, the menu button's included, and only closes the menu. While `busy`, a command runs on the project:
// the items are aria-disabled, not disabled, so the focused item keeps focus and the arrow keys still move through them.
export function ProjectMenu({
  name,
  automatic,
  busy,
  trigger,
  actions,
  onToggleAutomatic,
  onClose,
}: {
  name: string;
  automatic: boolean;
  busy: boolean;
  trigger: RefObject<HTMLButtonElement | null>;
  // Each item's label and what it does once the menu has closed.
  actions: [string, () => void][];
  onToggleAutomatic: () => void;
  onClose: () => void;
}) {
  const menu = useRef<HTMLDivElement>(null);

  // Closes the menu and puts focus back on the menu button.
  function closeAndRefocus() {
    onClose();
    trigger.current?.focus();
  }

  useLayoutEffect(() => {
    const m = menu.current!;
    const sidebar = trigger.current!.closest(".sidebar")!;
    const top = trigger.current!.parentElement!.getBoundingClientRect().top;
    m.style.left = `${sidebar.getBoundingClientRect().right}px`;
    m.style.top = `${Math.max(0, Math.min(top, window.innerHeight - m.offsetHeight))}px`;
    m.querySelector("button")?.focus();
    sidebar.addEventListener("scroll", onClose, true);
    window.addEventListener("resize", onClose);
    return () => {
      sidebar.removeEventListener("scroll", onClose, true);
      window.removeEventListener("resize", onClose);
    };
    // Placed once, on opening.
  }, []);

  return (
    <>
      <MenuBackdrop onDismiss={closeAndRefocus} />
      <div
        ref={menu}
        role="menu"
        aria-label={`Actions for ${name}`}
        aria-busy={busy || undefined}
        className="menu"
        onKeyDown={(e) => moveMenuFocus(e, menu.current!, closeAndRefocus)}
        // Mousedown would blur the menu (WebKit does not focus a clicked button), so keep focus where it is.
        onMouseDown={(e) => e.preventDefault()}
        // Tab or Shift+Tab out of the menu, or the window losing focus, closes it.
        onBlur={(e) => {
          if (!menu.current?.contains(e.relatedTarget as Node | null)) onClose();
        }}
      >
        {actions.map(([label, action]) => (
          <MenuAction
            key={label}
            label={label}
            busy={busy}
            onChoose={() => {
              onClose();
              action();
            }}
          />
        ))}
        <hr />
        <button
          role="menuitemcheckbox"
          aria-checked={automatic}
          aria-disabled={busy || undefined}
          tabIndex={-1}
          title="Move to the next Claude account when one reaches its switch threshold"
          onClick={(e) => {
            if (!busy) onToggleAutomatic();
            e.currentTarget.focus();
          }}
        >
          Automatic account switching
          <span className="switch" aria-hidden="true" />
        </button>
      </div>
    </>
  );
}
