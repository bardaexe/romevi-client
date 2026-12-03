# The agent tool

```sh
node <kit>/vilauncher-agent.mjs <command> [arguments] [--json]
node scripts/vilauncher-agent.mjs <command> ...   # from a VILauncher source checkout (or pnpm agent)
```

Node.js 22 or later, no dependencies. From the kit it finds the launcher's program in
`kit.json`; from a source checkout, in `src-tauri/target`.

## Commands

| Command | Needs | Does |
| --- | --- | --- |
| `status` | nothing | Folders, Developer mode, agent access, tools, free space, projects, builds. Start here. |
| `projects` | nothing | The projects in `settings.json` |
| `doctor` | nothing | Developer tools and versions: git, cargo, rustc, rustup, node, cmake, python, REA, agent CLIs |
| `log <repo> [--entry <name>]` | nothing | The last job's output, or a kept log by name |
| `logs <repo>` | nothing | Kept job logs, newest first (needs "Keep every job's log") |
| `game-logs <repo> [--tail <n>]` | nothing | VIctory's newest `play-*.log` (Windows) and the project's `crashes.log` files |
| `patch-status <repo>` | nothing | `git status`, diff stat, commits since the installed build |
| `patch-export <repo> --out <file>` | nothing | The clone's diff against the built commit, to a new file |
| `report <repo> --out <file>` | nothing | Markdown debug report (build, changes, job log, game and crash logs), to a new file |
| `fix <repo> --yes` | agent access, launcher closed | Fix and verify through the launcher's `--fix` |
| `patch-apply <repo> <file> --yes` | agent access | `git apply` to the working tree, no commit |
| `test <repo> --yes [--clippy]` | agent access | The project's `cargo test --workspace` (clippy `-D warnings` first with `--clippy`), in a separate target folder |
| `deps [<repo>]` | the launcher's program | Runtime dependencies and the build's libraries |
| `dev-run <repo> --yes` | agent access, launcher closed | Run in console; waits until the program exits |
| `runs <repo>` | nothing | Console runs, newest first |
| `run-log <repo> [--entry <name>] [--tail <n>]` | nothing | A console run's output and exact command |
| `harness <repo> --yes [--scenario <name>] [--minutes <n>]` | test harness and agent access on, launcher closed | One test harness run and its verdict; exit 0 pass, 4 fail, 3 error (`harness.md`) |
| `harness-list <repo>` | test harness on | The scenarios a project can run |
| `harness-results <repo> [--last <n>]` | test harness on | The newest verdicts |
| `help` | nothing | The list and the rules |

Default tail is 400 lines.

## Rules it enforces

- Never deletes. `--out` never overwrites; pick a new file outside the launcher's folder.
- Never writes `data/`, never reads saves; reads only files named `crashes.log` there.
- Prints no secrets, environment values or home-folder paths (`<private>`).
- Runs no shell and no command from its arguments: only git, cargo test and clippy,
  `--version` checks and the launcher's `--fix` / `--dev-run`.
- `patch-apply` refuses paths outside `repos/<slug>`, `.git` paths, symlinks, submodules,
  binary changes, non-Git diffs and files over 2 MB, and runs `git apply --check` first.
- Never commits, pushes or changes Git config.
- `fix`, `patch-apply`, `test` and `dev-run` are recorded in `<workspace>/logs/agent-actions.log`.
- Exit codes: 0 ok, 1 refused, 2 usage, 3 failure. Errors on stderr.

## Typical flow

```
status -> log <repo> -> (change on a branch in repos/<slug>) -> patch-export <repo> --out <file>
-> show the patch -> patch-apply <repo> <file> --yes -> fix <repo> --yes -> status
```
