// A GitHub account (a team has a name and no login); `name` is the real name, empty or missing if it has none.
export type Person = { login?: string | null; name?: string | null };
export const who = (p: Person) => (p.login && p.name ? `${p.login} (${p.name})` : p.login || p.name || "");
