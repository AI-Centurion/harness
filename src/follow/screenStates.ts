// The parts of the screen a follower sees as the presenter has them: open menus, tabs, folds, filters. Each has a key
// that is the same in every window, so it names the item, project or session it belongs to.
import { type Dispatch, type SetStateAction, useEffect, useLayoutEffect, useMemo, useState } from "react";
import { type ScreenState } from "./messages";
import { useFollowSession } from "./session";

type Options = {
  // Part of the sidebar, which invited people do not have.
  ownerOnly?: boolean;
};

const onScreen = new Map<string, ScreenState>();
export const statesOnScreen = () => onScreen;

const kindOf = (value: unknown) => (Array.isArray(value) ? "array" : value === null ? "null" : typeof value);

// The presenter's value for `key` while this window follows them and their window has it; else undefined.
function usePresented<T>(key: string, own: T): T | undefined {
  const sent = useFollowSession((s) => s.states[key]) as { value: T } | undefined;
  // From another person's browser: a value of another kind than this window's own could break the page.
  const usable = sent && (own === null || sent.value === null || kindOf(sent.value) === kindOf(own));
  return usable ? sent.value : undefined;
}

function usePublished(key: string, value: unknown, ownerOnly?: boolean) {
  useLayoutEffect(() => {
    onScreen.set(key, { value: { value }, ...(ownerOnly && { project: "" }) });
    return () => void onScreen.delete(key);
  }, [key, JSON.stringify(value), ownerOnly]);
}

// useState for a part of the screen that followers see as the presenter has it. It keeps the presenter's last value
// when following ends, so the page stays as it is.
export function useFollowedState<T>(key: string, initial: T | (() => T), { ownerOnly }: Options = {}): [T, Dispatch<SetStateAction<T>>] {
  const [own, setOwn] = useState(initial);
  const presented = usePresented(key, own);
  useEffect(() => {
    if (presented === undefined) return;
    const keep = () => setOwn(() => presented);
    keep();
    // Again at the end, over what the page itself changed meanwhile, such as a menu closed as it lost the focus.
    return keep;
  }, [presented]);
  const value = presented === undefined ? own : presented;
  usePublished(key, value, ownerOnly);
  return [value, setOwn];
}

// For a part of the screen whose own value `own` is saved: the presenter's value while following, and the person's own
// again after, so following changes nothing they saved.
export function useFollowedValue<T>(key: string, own: T, { ownerOnly }: Options = {}): T {
  const presented = usePresented(key, own);
  const value = presented === undefined ? own : presented;
  usePublished(key, value, ownerOnly);
  return value;
}

// useFollowedState for a set of names, such as the open files of a list.
export function useFollowedSet(key: string, initial: string[] = [], options: Options = {}): [Set<string>, (change: (set: Set<string>) => Set<string>) => void] {
  const [names, setNames] = useFollowedState(key, initial, options);
  const set = useMemo(() => new Set(names), [names]);
  return [set, (change) => setNames((now) => [...change(new Set(now))])];
}
