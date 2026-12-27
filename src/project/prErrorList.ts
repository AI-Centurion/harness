// One entry per distinct message among the folders' failures to read their repository (`repoErrors`) and their pull
// request polls' errors (`prsErrors`: loading the list, or cleaning up after a merge), both by folder, with the
// names of the repositories that gave it (`label`). A folder whose repository could not be read shows only that failure.
export function listPrErrors(repoErrors: Record<string, string>, prsErrors: Record<string, string>, label: (cwd: string) => string) {
  const byMessage = new Map<string, string[]>();
  for (const [cwd, message] of Object.entries({ ...prsErrors, ...repoErrors })) {
    const repositories = byMessage.get(message);
    if (repositories) repositories.push(label(cwd));
    else byMessage.set(message, [label(cwd)]);
  }
  return [...byMessage].map(([message, repositories]) => ({ repositories: repositories.join(", "), message }));
}
