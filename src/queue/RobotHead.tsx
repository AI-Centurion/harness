// The 🤖 for Fable's work: an item a Fable conversation added, or a pull request the judge lets merge by itself.
export function RobotHead({ title }: { title: string }) {
  return (
    <span className="robot-head" title={title} aria-label={title} role="img">
      🤖
    </span>
  );
}
