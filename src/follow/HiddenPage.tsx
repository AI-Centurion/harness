import { usePresenter } from "./FollowControls";

// In place of the page while the presenter is on one this person was not invited to.
export function HiddenPage() {
  const name = usePresenter()?.name ?? "The presenter";
  return (
    <div className="empty" role="status">
      <p>{name} is on something you can't see.</p>
      <p className="muted">Your screen follows again when they open something you were invited to.</p>
    </div>
  );
}
