# Working on ROME VI itself

For changes to the launcher's own source (Tauri 2, Rust, React, TypeScript). Read the
repository's `CLAUDE.md` first; it wins over this file.

## Layout

| Path | Holds |
| --- | --- |
| `src/` | The React window. `src/app/` the shell, `src/features/<area>/` per screen, `src/state/` the store (`run(call)`, slices such as `useSettings`), `src/api/` one typed function per action and `src/api/types/` the snapshot and `Action` types (`src/lib/types.ts` re-exports them). |
| `src/dev/mock.ts`, `src/dev/mock/` | The browser mock backend (`pnpm dev`), one file per area. Keep it in step with `src/api/types/`. `?platform=macos` previews macOS. |
| `src/lib/compat.ts` | Judges a build against the PC (yes / close / no). |
| `src-tauri/src/` | The Rust launcher, in layers (`scripts/layers.toml`): `core/`, `platform/`, `net/`, `job/`, the areas (`settings/`, `projects/`, `build/`, `play/`, `fix/`, `mods/`, `online/`, ...), `app/` (state, jobs), `api/actions/<area>.rs` (the `Action` enum by area and its handlers), `api/view/` (the snapshot), `api/commands.rs`, `window/`, `cli/`. |
| `src-tauri/src/platform/` | Everything that differs per system: `mod.rs` and its files per job dispatch to `windows/`, `macos.rs`, `linux.rs`. Other modules need no `#[cfg]`. |
| `src-tauri/src/core/brand.rs` | Names, folders, `PROJECT_SOURCES` (the project list). |
| `src-tauri/src/dev/kit.rs`, `dev/run.rs`, `dev/tools.rs`, `fix/runtime_deps.rs` | Developer mode: agent kit, Run in console, tools, runtime check. |
| `scripts/romevi-agent.mjs`, `scripts/romevi-mcp.mjs` | Agent tool and MCP server (copied into the kit). |
| `skills/romevi/` | This skill (copied into the kit). |
| `docs/` | `DEVELOPER.md`, `I18N.md`, `MACOS.md`, `DESIGN.md` and screenshots. |

A new action: pick its area, add a variant to `<Area>Action` in `api/actions/<area>.rs`
(serde `snake_case` with `type`; the window sends `{ "area": "<area>", "type": "...", ... }`),
handle it in that file's `act_<area>`, add it to the area's union in `src/api/types/<area>.ts`,
a function in `src/api/<area>.ts`, a sample line in `src-tauri/tests/golden/actions.jsonl`, and
its handling to `src/dev/mock/<area>.ts`.

## Checking a build

```sh
pnpm ci:check                                   # typecheck, translations, vite build, cargo test
node scripts/ci.mjs --only typecheck,vite,test --json   # a subset; writes .ci/last-run.json
node scripts/ci.mjs --tauri --keep-going        # also the installer / .app / AppImage
pnpm -s exec tsc --noEmit -p .                  # types only
cd src-tauri && cargo fmt && cargo test --locked <filter>
```

A failing step prints its last 40 lines. Fix the first error, rerun with `--only`. The tree
must build on Windows, macOS and Linux (CI runs all three). `cfg!(windows)` is fine for one
branch; code that names a system's own symbol needs a real `#[cfg]`.

If `pnpm tauri dev` is running, every saved Rust file rebuilds the player's window: batch Rust
edits.

## Translations

The window speaks English, German, zh-TW, zh-CN, French, Hungarian, Spanish, Russian,
Brazilian Portuguese and Polish (`docs/I18N.md`).

- UI text goes through `t` / `<Trans>` from `@/i18n`. English in
  `src/i18n/messages/en/<namespace>.ts`, a translation in every other language's file
  (`satisfies Translation<typeof en>`: a missing key is a type error).
- Launcher messages that reach the window are `msg!` (like `format!`) or `msg_str!` in Rust,
  translated in `src-tauri/locales/<locale>/*.json`. Placeholders keep their names.
- `pnpm i18n:check` and `cargo test` fail on a missing translation or English left in UI code.
- Logs, problem reports, the agent tool and the CLI stay English.

## Working tree

Other people's uncommitted edits are often in the tree. Do not revert or reformat files you
did not change, and do not commit unless asked.
