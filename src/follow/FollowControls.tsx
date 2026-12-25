import { type Person } from "./messages";
import { personStyle } from "./personColor";
import { follow, setDrawing, stopFollowing, stopPresenting, useFollowSession, useIsFollowing, useIsPresenting } from "./session";
import { followMe } from "./start";

export const usePresenter = () => useFollowSession((s) => s.people.find((p) => p.id === s.presenter));

export function FollowMeButton() {
  if (useIsPresenting()) return null;
  return (
    <button type="button" className="follow-me" data-follow-allowed title="Show everyone in this chat what you are looking at, as you move" onClick={(e) => (e.stopPropagation(), followMe())}>
      Follow me
    </button>
  );
}

// Who presents and who follows them, with this person's way in or out. Null while nobody presents.
export function FollowControls() {
  const presenter = usePresenter();
  const presenting = useIsPresenting();
  const following = useIsFollowing();
  const people = useFollowSession((s) => s.people);
  const drawing = useFollowSession((s) => s.drawing);
  const rejoins = useFollowSession((s) => s.followed === s.presenter);
  if (!presenter) return null;
  const followers = people.filter((p) => p.following);
  return (
    <div className="follow-controls" data-follow-allowed>
      <span className="follow-status" role="status">
        <PersonDot person={presenter} />
        {presenting ? "You are presenting" : following ? `You are following ${presenter.name}` : `${presenter.name} is presenting`}
      </span>
      {followers.length > 0 && (
        <span className="followers" title={`Following: ${followers.map((p) => p.name).join(", ")}`}>
          {followers.map((p) => (
            <span key={p.id}>
              <PersonDot person={p} />
              {p.name}
            </span>
          ))}
        </span>
      )}
      {presenting && (
        <button type="button" aria-pressed={drawing} title="While on, your clicks and drags draw on everyone's screen instead of working the app" onClick={() => setDrawing(!drawing)}>
          Draw
        </button>
      )}
      {presenting ? (
        <button type="button" onClick={stopPresenting}>
          Stop presenting
        </button>
      ) : following ? (
        <button type="button" onClick={stopFollowing}>
          Stop following
        </button>
      ) : (
        <button type="button" onClick={follow}>
          {rejoins ? "Rejoin" : "Follow"}
        </button>
      )}
    </div>
  );
}

const PersonDot = ({ person }: { person: Person }) => <span className="person-dot" style={personStyle(person.color)} aria-hidden="true" />;
