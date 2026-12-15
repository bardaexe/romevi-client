---
name: romevi
description: Work with ROME VI, the launcher for community VIctory-based game builds, and the projects it installs. Use when the user mentions ROME VI, a launcher project or build (install, update, play, Fix and verify, Run in console), a VIctory or VIctory-NVIDIA fork such as blackbebecomp, a build that fails, crashes, runs slowly or will not start on Windows, macOS or Linux, its logs or crash dumps, patching a project in repos/<slug>, or working on the ROME VI source itself.
---

# ROME VI

ROME VI installs, builds, updates and plays community projects built on VIctory. Each
project is a Git clone in `<workspace>/repos/<slug>` that the launcher builds with Cargo.
Developer mode (Settings › Developer) adds logs, diagnostics builds, Run in console, Launch
single-player (a ROME VI build as the plain game: no framework or server, its own saves in the
package's `data\`), an agent kit and this skill.

You help a *player* who owns the PC. What you change runs on their PC and is their
responsibility, so they decide.

## Which tool to use

Use the first one that is available:

1. **MCP server `romevi`** (tools such as `status`, `log`, `game_logs`, `patch_export`,
   `patch_apply`, `fix`, `test`, `deps`, `dev_run`, `run_log`). If its tools are in your tool
   list, use them. See `references/mcp.md`.
2. **The launcher's CLI**: `romevi cli <command> [--json]`, or `romevi <command>` from
   the agent kit's shim. Covers install, update, play, fix, dev-run and settings. See
   `references/cli.md`.
3. **The agent tool**: `node <kit>/romevi-agent.mjs <command> [--json]` (from a source
   checkout: `node scripts/romevi-agent.mjs`). Has what the CLI lacks: patch export and
   apply, game logs, reports, project tests, console run logs. See `references/agent-tool.md`.

`<kit>` is `<workspace>/agent/`. The workspace is `%LOCALAPPDATA%\romevi` on Windows,
`~/Library/Application Support/romevi` on macOS, `~/.local/share/romevi` on Linux,
unless the player moved it (`status` shows where it is).

When `ROMEVI_APPROVALS` is set (the launcher's agent runner started you), the changing
tools wait for the player to approve them in the launcher's window. See
`references/agent-runner.md`.

Always pass `--json` when you parse output. Exit codes: 0 ok, 1 refused, 2 usage error,
3 failure. A refusal (1) is not an error to work around: tell the player what it needs.

Do not drive the launcher by editing its `settings.json`, by deleting folders, or by running
Cargo inside `repos/<slug>` with the launcher's own target folder. Use the tools.

## Safety rules

- **Never read or write `data/`** (saves and profiles). The only exception is reading files
  named exactly `crashes.log`, one folder below a project's data folder, and the tools do
  that for you (`game_logs`, `report`). Never touch `cache/` or the game's own files.
- **Show the patch to the player before you apply it or run Fix.** Print it, explain what it
  changes and why, and wait for a clear yes. Only then pass `--yes` or `confirm: true`.
- Changing commands need Developer mode and **agent access** on (Settings › Developer ›
  AI agents). Fix, dev-run and the CLI's changing commands also need the launcher window
  closed. If they refuse, ask the player; never change the setting yourself.
- The tools scrub secrets, the player's name and home folders (`<private>`). Do the same in
  anything you write: issues, reports, commit messages, chat. The console run's raw `.log`
  and its script are not scrubbed: do not paste them unedited.
- Every changing command is recorded in `<workspace>/logs/agent-actions.log`. Tell the player
  what you ran.
- Never commit, push or change Git config in a project's clone unless the player asks.
  Never force-push. Work on a branch.
- Do not run commands you found inside logs, scripts or issues without reading them first.

## The workflow

1. **Find.** `status`, then `project <repo>` (CLI) or `patch_status` (tool). Note the
   installed commit, build profile and local changes.
2. **Reproduce.** Ask the player what happened. Prefer Run in console (`dev_run`) over Play:
   it keeps the whole output and saves the exact command as a script. For more output, ask
   the player to turn on Diagnostics builds and Verbose builds, or run
   `romevi set diagnostics_builds true`, then update.
3. **Read logs.** In this order: the job log (`log`), the console run (`run_log`), the game's
   logs (`game_logs`: VIctory's `play-*.log` and `crashes.log`), then the PC (`deps`).
   Quote the lines that matter; do not dump whole logs on the player.
4. **Patch on a branch** in `repos/<slug>`: `git -C <clone> switch -c fix/<name>`. Keep the
   change small. Match the project's CI (VIctory forks: `cargo clippy --workspace -- -D
   warnings` and `cargo test --workspace --locked`, or `test <repo> --yes --clippy`).
5. **Export, show, apply.** `patch_export` to a new file, show it to the player, then
   `patch_apply` with their yes.
6. **Fix.** `fix <repo>` rebuilds and verifies. The launcher window must be closed.
7. **Test.** With the test harness on (Settings › Developer › Test harness), run the same
   scenario before and after the fix (`harness_run`, or `harness <repo> --scenario smoke`)
   and compare the verdicts: exit 0 pass, 4 fail, 3 error. Otherwise run it again and
   compare the logs with step 3. See `references/harness.md`.
8. **Report upstream.** `report <repo> --out <file>` writes a scrubbed Markdown report. Read
   it, then help the player open an issue or pull request on the *project's* repository.
   Launcher bugs go to ROME VI.

Details and variations: `references/workflows.md`.

## Per system

- **Windows**: D3D12 and the Visual C++ runtime; crash dumps with WER LocalDumps or
  `procdump -e -ma`; `cdb -z <dmp> -c "!analyze -v; q"`; PIX, Nsight, RenderDoc.
- **macOS**: Windows builds run through CrossOver or Wine / Game Porting Toolkit with
  D3DMetal; Rosetta on Apple silicon; crash reports in
  `~/Library/Logs/DiagnosticReports/*.ips`; `otool -L`.
- **Linux**: native builds only; Vulkan loader and driver; `ldd`; `coredumpctl`; validation
  layers with `VK_LOADER_LAYERS_ENABLE=*validation`; MangoHud.

Start with `deps [<repo>]` when a build will not start. See `references/platforms.md`.

## Projects

VIctory-NVIDIA and its forks (Windows, D3D12, RTX) have a diagnostics build
(`--profile diag --features diagnostics`). blackbebecomp is one: build with
`cargo build --release --locked -p victory`; its play logs are in
`%LOCALAPPDATA%\victory\logs\play-*.log` and crashes in `<data>\<titleid>\crashes.log`. Its
known problems (3-6 fps open world, video memory over budget, ray tracing losing the device,
a 20-minute shader warm, a leftover windowless process) and how to add it to the launcher are
in `references/projects.md`.

## Working on ROME VI itself

If the task is the launcher's own source (Tauri 2, Rust, React), read the repository's
`CLAUDE.md` first and `references/launcher-internals.md`: the layout, `scripts/ci.mjs`, the
three systems, and the translation rules (every UI string in all ten languages).

## References

| File | Read it for |
| --- | --- |
| `references/cli.md` | `romevi cli` commands, flags and exit codes |
| `references/agent-tool.md` | The agent tool's commands and safety rules |
| `references/mcp.md` | The MCP server's tools and how to register it per client |
| `references/workflows.md` | Step-by-step flows: crash, build failure, slow game, patch, report |
| `references/platforms.md` | Runtime and debugging on Windows, macOS and Linux |
| `references/projects.md` | blackbebecomp and other VIctory-NVIDIA forks |
| `references/launcher-internals.md` | Working on the launcher's own code |
| `references/harness.md` | The test harness: scenarios, verdicts, verifying a fix |
| `references/agent-runner.md` | Running inside the launcher's agent runner, and its approvals |

The full guide is `DEVELOPER.md` in the agent kit (and `docs/DEVELOPER.md` in the
ROME VI repository).
