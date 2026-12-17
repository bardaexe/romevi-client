# ROME VI launcher: notes for Claude Code

@AGENTS.md

AGENTS.md above is the whole guide (it holds what this file used to say). In short:

- Before you say a change works: `pnpm ci:check` (or the failing step with
  `node scripts/ci.mjs --only <step>`). Report the real result lines.
- Keep to the layers and caps of `scripts/layers.toml`; the baselines only shrink.
- UI text goes through `t` / `<Trans>`; launcher messages are `msg!` / `msg_str!`.
- The look follows `docs/DESIGN.md` and `docs/design/screens/`.
- Commit what you change, never other people's uncommitted files; push only when the owner asks.
- Never print `account.json`, `settings.json` values or other secrets.
