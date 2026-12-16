export const QUALITY_HELP =
  "Production adds two rules for new work: keep pull request descriptions short and factual, and attach before and after screenshots of screen changes. Each pull request a queue item opens also gets a ticket of its own at the top of the queue that runs the code clean-up skill (deklonk) on the files it changed. That ticket's pull request merges into the first one's branch, and the first one cannot be merged until it has.";

// Prototype, the drawn switch, Production; the word for the state that is not chosen is muted.
export function QualityLabel({ production }: { production: boolean }) {
  return (
    <>
      <span className={production ? "off" : undefined}>Prototype</span>
      <span className="switch" aria-hidden="true" />
      <span className={production ? undefined : "off"}>Production</span>
    </>
  );
}
