// "Show all" adds the pull requests I am not involved in; once they are listed it reads "Show fewer" and takes them out again.
export function ShowAllButton({ all, gap, onClick }: { all: boolean; gap: boolean; onClick: () => void }) {
  return (
    <li>
      <button className="item muted" aria-expanded={all} onClick={onClick}>
        {gap && <span className="mark" />}
        <span className="label">{all ? "Show fewer" : "Show all"}</span>
      </button>
    </li>
  );
}
