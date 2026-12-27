// A message every folder gives (GitHub's hourly limit) shows once, without a folder name.
export function PrErrors({ errors, pre }: { errors: Record<string, string>; pre: (cwd: string) => string }) {
  const entries = Object.entries(errors);
  return entries
    .filter(([cwd, error]) => entries.find(([, other]) => other === error)![0] === cwd)
    .map(([cwd, error]) => {
      const text = `${entries.filter(([, other]) => other === error).length > 1 ? "" : pre(cwd)}${error}`;
      return <p key={cwd} className="muted error-note" title={text}>{text}</p>;
    });
}
