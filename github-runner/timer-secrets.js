// The repository secrets a timer's prompt needs, as the calling workflow passes them: one JSON object of names and
// values, since a shared workflow takes only secrets it names itself.
const NAME = /^[A-Za-z_][A-Za-z0-9_]*$/;

export function readSecrets(json) {
  const secrets = Object.entries(parsed(json || "{}"));
  for (const [name, value] of secrets) {
    if (!NAME.test(name)) throw new Error("A secret's name is not one GitHub allows.");
    if (!value) throw new Error(`The repository has no secret ${name}, which this timer needs. Add it in the repository's settings.`);
  }
  return Object.fromEntries(secrets);
}

// JSON.parse's own error quotes the text, and the error goes into the Actions log.
function parsed(json) {
  try {
    return JSON.parse(json);
  } catch {
    throw new Error("The calling workflow's TIMER_SECRETS is not JSON.");
  }
}

// A script that sets the secrets, which claude runs before each command (CLAUDE_ENV_FILE):
// CLAUDE_CODE_SUBPROCESS_ENV_SCRUB takes every variable that looks like a credential out of its commands, these included.
export const secretsScript = (secrets) =>
  Object.entries(secrets).map(([name, value]) => `export ${name}='${value.replaceAll("'", `'\\''`)}'\n`).join("");

// The workflow commands that hide the secrets in the Actions log. GitHub hides only the JSON object by itself, and hides
// a value line by line.
export const maskCommands = (secrets) =>
  Object.values(secrets).flatMap((value) => value.split(/\r?\n/)).filter((line) => line.trim()).map((line) => `::add-mask::${line.replaceAll("%", "%25")}`);

// Shorter values, such as a region's name or "true", also stand in ordinary text.
const SHORTEST_CHECKED = 8;

// Throws when `text` holds one of `values`, or a line of one: an issue can be read by everyone who can read the repository.
export function refuseSecrets(text, values) {
  const lines = values.flatMap((value) => value.split(/\r?\n/)).map((line) => line.trim());
  if (lines.some((line) => line.length >= SHORTEST_CHECKED && text.includes(line))) {
    throw new Error("The text holds a secret's value, and everyone who can read the repository can read its issues. Nothing was written: take the value out and try again.");
  }
}
