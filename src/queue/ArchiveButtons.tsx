// Archive item, or for an item with a pull request, a choice between closing it and keeping it open.
export function ArchiveButtons({ pr, archiving, archive }: { pr: number | null; archiving: boolean; archive: (closePr: boolean) => void }) {
  return (
    <>
      {pr ? (
        <button type="button" className="close" disabled={archiving} onClick={() => archive(true)}>
          Archive and close #{pr}
        </button>
      ) : null}
      <button type="button" className="close" disabled={archiving} data-primary onClick={() => archive(false)}>
        {archiving ? "Archiving…" : pr ? `Archive, keep #${pr} open` : "Archive item"}
      </button>
    </>
  );
}
