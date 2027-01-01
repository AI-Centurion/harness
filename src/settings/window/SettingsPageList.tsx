import { Fragment, type ReactNode, useRef } from "react";
import { SettingsIcon, type SettingsIconName } from "./SettingsIcon";

// One page of a settings window. `state` is what the phone's list shows beside its name, such as "Signed in".
// `startsGroup`: a line separates it from the pages before it.
export type SettingsPage = { name: string; icon: SettingsIconName; state?: string; startsGroup?: boolean; content: ReactNode };

// An id holds no spaces: aria-controls would read them as more than one id.
export const panelId = (id: string, page: string) => `${id}-${page.replaceAll(" ", "-")}`;
export const tabId = (id: string, page: string) => `${panelId(id, page)}-tab`;

// The pages of a settings window. Arrow keys, Home and End move between them, and open the one they reach except on
// the phone, where opening a page hides the list.
export function SettingsPageList(props: { pages: SettingsPage[]; open: string; openPage: (name: string) => void; id: string; phone: boolean }) {
  const { pages, open, openPage, id, phone } = props;
  const list = useRef<HTMLDivElement>(null);
  const tabs = () => [...(list.current?.querySelectorAll<HTMLElement>('[role="tab"]') ?? [])];
  return (
    <div
      ref={list}
      className="settings-pages"
      role="tablist"
      aria-label="Settings"
      aria-orientation="vertical"
      onKeyDown={(e) => {
        const at = tabs().indexOf(document.activeElement as HTMLElement);
        const n = pages.length;
        const next = (at + 1) % n;
        const previous = (at + n - 1) % n;
        const to = { ArrowDown: next, ArrowRight: next, ArrowUp: previous, ArrowLeft: previous, Home: 0, End: n - 1 }[e.key];
        if (at < 0 || to === undefined) return;
        e.preventDefault();
        tabs()[to].focus();
        if (!phone) openPage(pages[to].name);
      }}
    >
      {pages.map(({ name, icon, state, startsGroup }) => (
        <Fragment key={name}>
          {startsGroup && <hr className="settings-separator" aria-hidden />}
          <button
            type="button"
            id={tabId(id, name)}
            role="tab"
            aria-selected={name === open}
            aria-controls={panelId(id, name)}
            tabIndex={phone || name === open ? 0 : -1}
            onClick={() => openPage(name)}
          >
            <SettingsIcon name={icon} size={phone ? 20 : 17} />
            {name}
            {phone && (
              <>
                {state && <span className="settings-page-state">{state}</span>}
                <SettingsIcon name="chevron" />
              </>
            )}
          </button>
        </Fragment>
      ))}
    </div>
  );
}
