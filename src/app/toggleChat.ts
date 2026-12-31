// What Cmd+Shift+C does: the same as the chat's own buttons. Embedded in the queue column, the chat shows when it is
// unfolded and the queue column is showing (the drawer open in the narrow layout, not dragged shut in the wide one);
// otherwise it is the separate drawer. When the column is hidden, the shortcut brings it back and unfolds the chat.
export type ChatToggle = {
  on: boolean;
  embedded: boolean;
  narrow: boolean;
  queueOpen: boolean;
  queueClosed: boolean;
  drawerOpen: boolean;
  setDrawerOpen: (open: boolean) => void;
  fold: { open: boolean; toggle: () => void; show: () => void };
  openQueue: () => void;
  showQueue: () => void;
};

export function toggleChat(c: ChatToggle) {
  if (!c.on) return;
  if (!c.embedded) return c.setDrawerOpen(!c.drawerOpen);
  const queueVisible = c.narrow ? c.queueOpen : !c.queueClosed;
  if (c.fold.open && queueVisible) return c.fold.toggle();
  if (!queueVisible) (c.narrow ? c.openQueue : c.showQueue)();
  c.fold.show();
}
