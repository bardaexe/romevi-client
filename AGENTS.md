# Working on the ROME VI launcher: a guide for contributors and coding agents

This file is for everyone who changes this repository, people and AI coding agents alike. It says
how work is done here so a change arrives ready to merge. [CONTRIBUTING.md](CONTRIBUTING.md) has
the license terms and the contributor agreement; [docs/DEVELOPER.md](docs/DEVELOPER.md) covers
Developer mode, the debugging toolbox and the safety rules for agents that work on a player's
builds.

**Agents:** read this file and CONTRIBUTING.md before your first edit. If a request conflicts
with a hard rule, the rule wins: stop and say so in your answer.

## What is here

- `src/`: the React UI. `src/app/` (the shell and dialog host), `src/features/<area>/` per screen,
  `src/state/` (the store and its slices), `src/api/` (the one way to the launcher: one file per
  area, a typed function per action; `src/api/types/` the types, `src/lib/types.ts` their barrel).
  `src/dev/mock.ts` and `src/dev/mock/<area>.ts` are the browser mock backend; keep them in step
  with `src/api/types/`.
- `src-tauri/src/`: the Rust launcher, in layers: `core/`, `platform/`, `net/`, `job/` and `runtime/`; the
  areas (`settings/`, `projects/`, `gamefiles/`, `build/`, `play/`, `saves/`, `fix/`, `mods/`,
  `game_settings/`, `bench/`, `online/`, `integrations/`, `dev/`, `selfupdate/`); `app/` (state,
  jobs, ticks); `api/` (`actions/<area>.rs`, `view/<area>.rs`, `commands.rs`); `window/`, `cli/`
  and `main.rs`. The project list comes from `brand::PROJECT_SOURCES` (`core/brand.rs`); its
  options and the PC-spec override are saved settings (`settings/saved.rs`), changed by actions
  in `api/actions/`.
- `src/lib/compat.ts` judges a build against the PC (yes / close / no); `withSpec` applies the
  player's own RAM and video memory.
- `pad-bridge/`: the controller bridge (its own Cargo project). `skills/romevi/`: the Claude Code
  skill the agent kit ships. `languages/`: player-made language packs.
- The window knows the system from `snapshot.brand.platform` (`windows`, `macos`, `linux`); the
  mock's `?platform=macos` previews macOS. macOS specifics are in `docs/MACOS.md`.

The launcher ships for Windows and Linux only; CI builds, tests and releases those two. The macOS
code paths stay in the tree but nothing builds or ships them. What differs between systems lives
in `src-tauri/src/platform/` (`mod.rs` and its files dispatch to `windows/`, `macos.rs` and
`linux.rs`), so other modules need no `#[cfg]`. `cfg!(windows)` is fine for a single branch;
code that names a system's own symbol needs a real `#[cfg]`.

## Hard rules

1. **No game content, no secrets, no personal data.** No game files, dumps, license keys,
   account files (`account.json`), tokens, names, emails or home-folder paths in commits, logs,
   tests or screenshots. Never print `settings.json` values or `romevi cli snapshot` output.
   Look at `git diff --staged` before every commit.
2. **Licenses follow the file.** The launcher began as a fork of VILauncher and Mandyhub: every
   file is GPL-3.0-or-later unless `LICENSE` section 3 and `scripts/license-map.toml` list it
   under the ROME VI Source-Available License (files written for ROME VI with no other author;
   change both lists together). Code from GPL projects never goes into a ROME VI file. A new
   source file starts with its license header: `python scripts/check-licenses.py --fix`.
3. **Never translate GTA V hashes or names** (weapons, vehicles, objects, animations) to this
   game's.
4. **Don't touch the workflows, signing or release scripts** unless the owner asked for exactly
   that change.

## Where code goes

- One responsibility per module, small files and functions, sections spaced apart. Unrelated
  parts don't reach into each other.
- **Layers** (`scripts/layers.toml`, checked by `node scripts/check-layers.mjs`): a module uses
  its own area, the neighbours listed for it and lower layers, never a higher one. `tauri::`,
  system `#[cfg]`s, HTTP agents and `Command::new` stand only where the file allows. Caps: Rust
  files 600 lines, functions 100, structs 25 fields; UI files 350 lines, components 180. The
  baselines (`scripts/layers-baseline.rust.json`, `.ui.json`) record today's breaks and only
  shrink: fix a new break, don't write it into the baseline.
- **One place for the game runtimes** (`src-tauri/src/runtime/`): what is particular to one (its
  name, files, switches, log words, options) stands there as data, and everything else asks it.
  `node scripts/check-runtime-names.mjs` fails on a name anywhere else in code or in a player's
  text; `scripts/runtime-names.json` holds the ones left, and only shrinks.
  `tests/golden/start-lines.txt` holds every line a game is started by.
- **No magic numbers.** A number whose meaning isn't obvious becomes a named constant with a doc
  comment (`///` in Rust, `/** */` in TypeScript) saying what it is and its unit. 0, 1, clear
  indexes, loop steps and design values in styles stay.
- **No cryptic short names.** Never bind a path or value to a short name to save typing (not
  `const D = rust.machine.defines`). Imports are fine; `i`/`j` indexes and one-line closures over
  a clearly named collection may stay short.
- Contracts don't change by accident: the actions' wire form, the snapshot's JSON, the
  `settings.json` keys, the `romevi cli` commands and the English messages. The golden tests
  (`src-tauri/tests/golden/`, `ROMEVI_GOLDEN_BLESS=1` rewrites them) catch changes; rewrite them
  only on purpose and say why in the commit.

## Languages

English is the only built-in language (`docs/I18N.md`). Every other language is a player-made
pack (`languages/*.json`, `src-tauri/src/core/i18n/pack.rs`); packs may be partial, and what they
leave out shows in English. UI text goes through `t` / `<Trans>` from `@/i18n` with its English in
`src/i18n/messages/en/<namespace>.ts`; launcher messages that reach the window are marked `msg!` /
`msg_str!` in Rust. `pnpm i18n:check` fails on English left in UI code or a broken pack; `cargo
test` on a malformed message or pack. Logs, problem reports and the agent tool stay English.

## UI design

`docs/DESIGN.md` and the screenshots in `docs/design/screens/` are the source of truth for the
look. When resolving a merge conflict in UI code, keep what they describe; a design change is
deliberate and updates both in the same commit. After a big merge or UI refactor, run `pnpm dev`,
then `pnpm design:shots`, and look at every PNG `git diff --stat docs/design/screens` lists.

## Build, test, check

Node.js 22, pnpm 10 and Rust stable with the MSVC toolchain on Windows (`rustup override set
stable-x86_64-pc-windows-msvc` here if your default is GNU).

- `pnpm ci:check` runs what CI runs: install, typecheck, layers, runtime names, translations, licenses, UI tests,
  vite build, and `cargo fmt --check`, clippy with `-D warnings` and `cargo test --locked` in
  `src-tauri` and `pad-bridge`. It stops at the first failure.
- `node scripts/ci.mjs --only typecheck,vite,test --json` runs a subset and writes
  `.ci/last-run.json`; `--keep-going` runs every step; `--tauri` also builds the bundle.
- A failing step prints its last 40 lines. Fix the first error, then rerun only that step with
  `--only`.
- Format Rust with `cargo fmt` (whole crate) in `src-tauri` and in `pad-bridge`.
- **Tests never depend on timing** (pass a clock in instead of sleeping) and must pass on Linux
  as well as Windows.

## Git

- Small changes go straight on `main`. Use a branch (and a worktree) only for a multi-phase plan
  or for agents working in parallel.
- Commit everything you change, in focused commits whose message says what and why. The tree
  often holds other people's uncommitted edits: don't revert, reformat or commit files you did
  not change. Outside contributors sign off (CONTRIBUTING.md).
- **Push only when the owner asks.** A push to `main` is checked on Linux; a release is run by
  hand from the Build workflow.

## Agent tools for a player's builds

The launcher has tools for agents that work on the game builds it manages (full guide:
`docs/DEVELOPER.md`). Use the first one available:

- The MCP server `scripts/romevi-mcp.mjs` (copied to `<workspace>/agent/` in Developer mode;
  register it with `claude mcp add --transport stdio romevi -- node <kit>/romevi-mcp.mjs`).
- The launcher's CLI: `romevi cli <command> [--json]` (`help`, `status`, `project <repo>`,
  `logs <repo>`, `deps`; changing: `install`, `update`, `play`, `fix`, `dev-run`, `set`, which
  need Developer mode, agent access and no launcher window).
- The agent tool, `node scripts/romevi-agent.mjs <command> [--json]` (or `pnpm agent`; `help`
  lists the commands):
  - Read-only, always allowed: `status`, `projects`, `log <repo>`, `patch-status <repo>`,
    `patch-export <repo> --out <file>` (writes only the new file, never overwrites).
  - Changing: `fix <repo> --yes` (the launcher's Fix and verify) and `patch-apply <repo> <file>
    --yes` (git apply to the working tree, never commits). Both need the player's **AI agent
    access** setting on (`agent_access: true` in the launcher's `settings.json`); without it they
    exit 1 and change nothing.
  - Flow: `status` -> `log <repo>` -> change on a branch in `repos\<slug>` -> `patch-export` ->
    `patch-apply` -> `fix` -> `status` again. Exit codes: 0 ok, 1 refused, 2 usage error,
    3 failure.
  - Changes run on the player's PC and are their responsibility: show the patch before `fix`.
    `fix` refuses while the launcher runs. It runs the launcher's `--fix <repo>` from
    `src-tauri/target/release/romevi` if that exists, else the debug build.
  - The tool never reads or writes `data\` (the saves) and prints no secrets, environment values
    or home-folder paths. A job's output is in `<workspace>\logs\<slug>.log` (scrubbed);
    `log <repo>` prints it.

The skill is `skills/romevi/` (SKILL.md plus `references/`); Settings › Developer › Install skill
copies it to `~/.claude/skills/romevi`. Keep the skill, `docs/DEVELOPER.md` and the tools in step.

## Patch notes

Players and server owners read the patch notes of every release, and the notes come from the
commit messages (`scripts/release-notes.py` gathers them). Every commit's message ends, before
its trailers, with its own notes:

```
Patch notes:
- Fixed: Other players' grenades, launchers and stun guns no longer show bullets.
- Under the hood: The server package keeps a resource's empty folders.
```

- One line per change, each starting with its group: **New** (something players or server
  owners could not do before), **Improved** (something that works better), **Fixed** (something
  that was broken) or **Under the hood** (build, tests, tooling, code cleanup and other internal
  work).
- Plain English for players and server owners: what changed for them, not how. No file or
  function names, commit hashes, links or internal code names. Each line is a full sentence.
- Cover every change, however small or internal: internal work goes under Under the hood. A
  commit without notes is listed by its subject under Under the hood, so write them.
- `Patch notes: none` only on a commit that changes nothing a release ships, such as one that
  only starts or skips a CI run. Commits that change no file are left out on their own.
- Commits that make one change together may carry the same line: a release lists it once. A
  merge commit carries no notes: the commits it brings in do.

## For AI agents

- Read the files you change and the tests beside them first. Search for every caller before you
  change a signature.
- Run the checks yourself and report their real result lines. Say what you could not run.
- Keep the diff to what was asked; put other ideas in your report, not in the code.
- Open design questions go to the owner first. Once the owner has decided, Opus 5.6
  researches, writes the plan and carries it out right after, with no second approval. While
  working, don't stop to ask what you can decide sensibly: decide, and list the decisions in your
  report.
- Subagents: as many as help, one per coherent piece of work (a repository, a feature, a research
  topic), never one per file. Agents working in parallel each get their own worktree, branch and
  `CARGO_TARGET_DIR`; the coordinating agent merges.
- Keep parallel builds few and cap their jobs (`-j`): the machine is shared. Bulk repetitive
  content goes to a cheaper model, and its output is reviewed.
- An agent that only runs tests or checks and reports the result uses a light model (Sonnet, low
  effort); judging a failure and fixing it stays with Opus.
- Check long-running subagents regularly; resume work a usage limit stopped once it resets.
- Stop only processes you started (a dev server you launched included). Never read or print
  secrets.
- No time estimates in plans or reports.
- **Plans, research notes and work logs are temporary.** When the work one describes is finished
  and merged, delete it in the same work; move what still holds into the lasting docs first.
  Never leave a finished plan behind, and never keep one "for history": git has it.
