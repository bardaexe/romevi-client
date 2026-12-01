# VILauncher CLI

```sh
VILauncher cli <command> [args] [--json]
vilauncher <command> [args] [--json]      # the agent kit's shim
```

`VILauncher` is the launcher's own program (`VILauncher.exe` on Windows; inside
`VILauncher.app/Contents/MacOS/` on macOS; the AppImage or `/usr/bin/vilauncher` on Linux).
`kit.json` in the agent kit names the program the player runs. From a source checkout it is
`src-tauri/target/release/VILauncher` (or `target/debug`).

`<repo>` is `owner/name` or the project's Git URL. `--json` prints one JSON object.

## Read-only

| Command | Output |
| --- | --- |
| `help` | The commands |
| `version` | The launcher's version |
| `status` | Folders, Developer mode, agent access, projects, builds |
| `projects [--installed]` | The project list, or the installed ones |
| `project <repo>` | One project: clone, installed commit, build, state |
| `logs <repo> [--tail N]` | The project's last job log, or its last N lines |
| `deps [<repo>]` | Runtime dependencies, and the libraries a build's program links |
| `snapshot` | The whole state the window gets |
| `settings` | The saved settings |
| `harness-list <repo>` | The test harness scenarios a project can run (test harness on) |
| `harness-results <repo> [--last N]` | The newest test harness verdicts (test harness on) |

## Changing

Need Developer mode on, agent access on, and no launcher window running.

| Command | Does |
| --- | --- |
| `install <repo>` | Install (clone and build) |
| `update <repo>` | Update to the newest commit and rebuild |
| `play <repo>` | Start the build as Play does |
| `fix <repo>` | Fix and verify |
| `dev-run <repo>` | Run in console: output to `logs/devrun/`, command saved as a script |
| `set <name> <true\|false>` | `name` is `keep_log_history`, `verbose_builds` or `diagnostics_builds` |
| `harness <repo> [--scenario X] [--minutes N]` | One test harness run and its verdict; also needs the test harness on. Exit 0 pass, 4 fail, 3 error (`harness.md`) |

Ask the player before every changing command, and say what it will do (an install or update
can take a long time and use many GB).

## Exit codes

| Code | Meaning | What to do |
| --- | --- | --- |
| 0 | ok | |
| 1 | refused | Read stderr. Usually Developer mode or agent access is off, or the launcher is open. Ask the player. |
| 2 | usage | Fix the command. |
| 3 | failure | Read stderr and the job log (`logs <repo>`). |

## Older flags

Still supported: `VILauncher --fix <repo>`, `--dev-run <repo>`, `--runtime-deps [<repo>]`,
`--dump-snapshot`. Prefer `cli`.
