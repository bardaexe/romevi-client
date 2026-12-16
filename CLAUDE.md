# ROME VI: notes for agents

## Checking a build

Run the same checks as CI, locally, before you say a change works:

- `pnpm ci:check` runs typecheck, vite build and `cargo test --locked`, stopping at the first failure.
- `node scripts/ci.mjs --only typecheck,vite,test --json` runs a subset and writes `.ci/last-run.json`.
- `node scripts/ci.mjs --tauri --keep-going` also builds the bundle (the installer on Windows, the `.app` and `.dmg` on macOS, the AppImage and `.deb` on Linux), and runs every step.

The launcher ships for Windows and Linux only; CI builds, tests and releases those two. The macOS code paths are still in the tree but nothing builds or ships them. What differs between them lives in `src-tauri/src/platform/` (`mod.rs` and its files per job dispatch to `windows/`, `macos.rs` and `linux.rs`), so other modules need no `#[cfg]` for those jobs. `cfg!(windows)` is fine for a single branch; code that names a system's own symbol needs a real `#[cfg]`.

On a failure, each failing step prints its last 40 lines with colour codes removed. Read that output first; `.ci/last-run.json` has the same lines for the failing step. Fix the first error, then rerun only the failing step with `--only`.

## Working tree

The tree often has other people's uncommitted edits. Do not revert or reformat files you did not change in this task, and do not commit unless asked.

## Languages

English is the only built-in language (docs/I18N.md). Every other language is a player-made language pack (`languages/*.json` in the repo, `src-tauri/src/core/i18n/pack.rs`), and packs may be partial: what they leave out shows in English. UI text goes through `t` / `<Trans>` from `@/i18n` with its English in `src/i18n/messages/en/<namespace>.ts`; launcher messages that reach the window are marked `msg!` / `msg_str!` in Rust. `pnpm i18n:check` fails on English left in UI code or a broken pack; `cargo test` on a malformed message or pack. Logs, problem reports and the agent tool stay English.

## Layout

- `src/` React UI: `src/app/` (the shell and dialog host), `src/features/<area>/` per screen, `src/state/` (the store and its slices), `src/api/` (the one way to the launcher: one file per area, a typed function per action; `src/api/types/` the types, `src/lib/types.ts` their barrel). `src/dev/mock.ts` and `src/dev/mock/<area>.ts` are the browser mock backend; keep them in step with `src/api/types/`.
- `src-tauri/src/` Rust launcher, in layers (`scripts/layers.toml`, checked by `node scripts/check-layers.mjs`): `core/`, `platform/`, `net/` and `job/`; the areas (`settings/`, `projects/`, `gamefiles/`, `build/`, `play/`, `saves/`, `fix/`, `mods/`, `game_settings/`, `bench/`, `online/`, `integrations/`, `dev/`, `selfupdate/`); `app/` (the launcher's state, jobs and ticks); `api/` (`actions/<area>.rs`, `view/<area>.rs`, `commands.rs`); `window/`, `cli/` and `main.rs`. The project list comes from `brand::PROJECT_SOURCES` (`core/brand.rs`); the list's options and the PC-spec override are saved settings (`settings/saved.rs`), changed by actions in `api/actions/`.
- `src/lib/compat.ts` judges a build against the PC (yes / close / no); `withSpec` applies the player's own RAM and video memory.
- The window knows the system from `snapshot.brand.platform` (Rust's `std::env::consts::OS`: `windows`, `macos`, `linux`); the mock's `?platform=macos` previews macOS. macOS specifics (Gatekeeper, the updater, entitlements, signing) are in `docs/MACOS.md`.

## UI design

`docs/DESIGN.md` and the screenshots in `docs/design/screens/` are the source of truth for the look (layout, sidebar and rail, nav, type, colour, motion, per-screen notes). When resolving a merge conflict in UI code, keep what they describe; a design change is deliberate and updates both in the same commit. After a big merge or UI refactor, run `pnpm dev`, then `pnpm design:shots`, and look at every PNG `git diff --stat docs/design/screens` lists (DESIGN.md says how to compare).

## For AI agents

The full guide is `docs/DEVELOPER.md`: Developer mode, the workflow, Run in console, runtime deps per OS, the debugging toolbox and the safety rules. Three tools work on the launcher's projects; use the first one available:

- The MCP server `scripts/romevi-mcp.mjs` (copied to `<workspace>/agent/` in Developer mode; register it with `claude mcp add --transport stdio romevi -- node <kit>/romevi-mcp.mjs`).
- The launcher's CLI: `romevi cli <command> [--json]` (`help`, `status`, `project <repo>`, `logs <repo>`, `deps`; changing: `install`, `update`, `play`, `fix`, `dev-run`, `set`, which need Developer mode, agent access and no launcher window).
- The agent tool below.

The Claude Code skill is `skills/romevi/` (SKILL.md plus `references/`); the agent kit ships it and Settings › Developer › Install skill copies it to `~/.claude/skills/romevi`. Keep the skill, `docs/DEVELOPER.md` and the tools in step.

`node scripts/romevi-agent.mjs <command> [--json]` (or `pnpm agent`) is the agent tool. Run `help` for the list.

- Read-only, always allowed: `status` (folders, agent access, tools, disk, projects, builds), `projects`, `log <repo>`, `patch-status <repo>`, `patch-export <repo> --out <file>` (writes only the new file, never overwrites).
- Changing: `fix <repo> --yes` (runs the launcher's Fix and verify) and `patch-apply <repo> <file> --yes` (git apply to the working tree, never commits). Both need the player's **AI agent access** setting on (`agent_access: true` in the launcher's `settings.json`: `%APPDATA%\romevi` on Windows, `~/Library/Application Support/romevi` on macOS, `~/.local/share/romevi` on Linux; missing means off). Without it they exit 1 and change nothing.
- Flow: `status` -> `log <repo>` -> make the change on a branch in `repos\<slug>` -> `patch-export <repo> --out <file>` -> `patch-apply <repo> <file> --yes` -> `fix <repo> --yes` -> `status` again.
- Exit codes: 0 ok, 1 refused, 2 usage error, 3 failure. Errors go to stderr.
- Changes run on the player's PC and are their responsibility. Show the patch to the player before `fix`.
- `fix` refuses while the launcher runs (ask the player to close it). It runs the launcher's `--fix <repo>` command from `src-tauri/target/release/romevi` (`romevi.exe` on Windows) if that exists, else the debug build. The launcher's `--fix` refuses too (exit 1) unless `agent_access` is true and no other ROME VI window runs. Build it with `cargo build --release` in `src-tauri`.
- The tool never reads or writes `data\` (the saves). It prints no secrets, env values or home-folder paths.
- When a job (Install, Update, Play, Fix and verify) ends, the launcher writes its output to `<workspace>\logs\<slug>.log` (header line with the time and stage, then the last 2000 lines, overwritten by each job, scrubbed of the player's name and folders). `log <repo>` prints that file, or says none exists yet. Never `data\`.
