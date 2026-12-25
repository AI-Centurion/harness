# Security

## Reporting a problem

Report it privately with [GitHub's report form](https://github.com/AI-Centurion/harness/security/advisories/new). Only the
maintainers can read it. Please don't open a public issue.

Say which version of Harness you use, what someone could do with the problem, and the steps that show it. Leave out real tokens
and private code.

## Supported versions

Only the [latest release](https://github.com/AI-Centurion/harness/releases/latest) gets fixes.

## What to know

- Agents run on your Mac as your user, in Claude Code's `auto` permission mode.
- Harness is not signed with an Apple developer certificate. Its updates are trusted because GitHub serves them from this
  repository: see [Updates](docs/guide.md#updates).
- A phone paired with Harness has full access to it. Remove a lost phone under **Pair phone**.
