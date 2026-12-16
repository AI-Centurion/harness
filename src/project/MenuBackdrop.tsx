// Covers the window behind a menu and takes every click and right-click outside it, only to call `onDismiss`.
export function MenuBackdrop({ onDismiss }: { onDismiss: () => void }) {
  return (
    <div
      className="menu-backdrop"
      onMouseDown={(e) => {
        e.preventDefault();
        e.stopPropagation();
      }}
      onClick={(e) => {
        e.stopPropagation();
        onDismiss();
      }}
      onContextMenu={(e) => {
        e.preventDefault();
        e.stopPropagation();
        onDismiss();
      }}
    />
  );
}
