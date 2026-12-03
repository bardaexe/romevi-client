# Working on VILauncher itself

For changes to the launcher's own source (Tauri 2, Rust, React, TypeScript). Read the
repository's `CLAUDE.md` first; it wins over this file.

## Layout

| Path | Holds |
| --- | --- |
| `src/` | The React window. `src/features/<area>/` per screen, `src/lib/types.ts` the snapshot and `Action` types, `src/lib/store.ts` the store and `run(action)`. |
| `src/dev/mock.ts` | The browser mock backend (`pnpm dev`). Keep it in step with `src/lib/types.ts`. `?platform=macos` previews macOS. |
| `src/lib/compat.ts` | Judges a build against the PC (yes / close / no). |
| `src-tauri/src/` | The Rust launcher. `launcher.rs` (state, jobs, saved settings), `launcher/actions.rs` (the `Action` enum and its handlers), `launcher/view.rs` (the snapshot). |
| `src-tauri/src/platform/` | Everything that differs per system: `mod.rs` dispatches to `windows.rs`, `macos.rs`, `linux.rs`. Other modules need no `#[cfg]`. |
| `src-tauri/src/brand.rs` | Names, folders, `PROJECT_SOURCES` (the project list). |
| `src-tauri/src/dev_kit.rs`, `dev_run.rs`, `dev_tools.rs`, `runtime_deps.rs` | Developer mode: agent kit, Run in console, tools, runtime check. |
| `scripts/vilauncher-agent.mjs`, `scripts/vilauncher-mcp.mjs` | Agent tool and MCP server (copied into the kit). |
| `skills/vilauncher/` | This skill (copied into the kit). |
| `docs/` | `DEVELOPER.md`, `I18N.md`, `MACOS.md`, `DESIGN.md` and screenshots. |

A new action: add a variant to `Action` in `launcher/actions.rs` (serde `snake_case` with
`type`), handle it, add it to the `Action` union in `src/lib/types.ts`, and to
`src/dev/mock.ts`.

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
