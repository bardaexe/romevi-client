# Developer guide

This guide is for people who build, test and debug the projects ROME VI installs, and for
the AI agents that help them. It covers Developer mode, the tools that come with it (the
command line, the agent tool, the MCP server and the Claude Code skill), the workflow from a
bug to a fix sent upstream, and how to debug a build on Windows, macOS and Linux.

You do not need any of this to play. A copy of this file is kept in the agent kit
(`<workspace>/agent/DEVELOPER.md`) while Developer mode is on, so it matches the launcher you
run.

## Contents

- [Folders](#folders)
- [Developer mode](#developer-mode)
- [The settings](#the-settings)
- [The workflow](#the-workflow)
- [Run in console](#run-in-console)
- [Test harness](#test-harness)
- [Runtime dependencies](#runtime-dependencies)
- [The command line (`romevi cli`)](#the-command-line-romevi-cli)
- [The agent tool](#the-agent-tool)
- [The MCP server](#the-mcp-server)
- [The Claude Code skill](#the-claude-code-skill)
- [Agent runner](#agent-runner)
- [Safety rules](#safety-rules)
- [Helping blackbebecomp](#helping-blackbebecomp)
- [Debugging toolbox](#debugging-toolbox)
- [Reverse engineering: REA and Ghidra](#reverse-engineering-rea-and-ghidra)

## Folders

The *workspace* is where ROME VI keeps projects. The player can move it in Settings; by
default it is:

| System | Workspace | Settings file |
| --- | --- | --- |
| Windows | `%LOCALAPPDATA%\romevi` | `%APPDATA%\romevi\settings.json` |
| macOS | `~/Library/Application Support/romevi` | `settings.json` in the same folder |
| Linux | `~/.local/share/romevi` (or `$XDG_DATA_HOME/romevi`) | `settings.json` in the same folder |

Inside the workspace:

| Path | Holds |
| --- | --- |
| `repos/<slug>` | The project's Git clone. Your changes go here, on a branch. |
| `data/` | Saves and profiles. Never touched by the tools below, except `crashes.log` (read only). |
| `logs/<slug>.log` | The last job's output (Install, Update, Play, Fix and verify), scrubbed. |
| `logs/history/<slug>/` | Every job's log, newest 30 per project (Keep every job's log). |
| `logs/devrun/` | Run in console: live logs, scripts and records. |
| `logs/harness/` | Test harness verdicts (JSON), the newest 50 per project. |
| `harness/` | Your own test harness scenarios (`*.json`), for every project. |
| `logs/agent-actions.log` | One line per changing command an agent ran. |
| `agent/` | The agent kit (Developer mode only). |

`<slug>` is the project's `owner/name` turned into a file name (`owner_name`).

## Developer mode

Settings › Developer › **Developer mode**. It is off by default.

Turning it on shows a warning first, which you accept once:

> Developer mode is for people who build, test and debug projects. It changes how builds are
> made and logged, and lets you install developer tools and connect AI agents. It is not
> needed to play, and what it does can break a build.

The warning lists the costs: diagnostics and verbose builds are slower, use more disk and can
behave differently from what players get; logs get much longer (names and folders are
removed, but read a log before you share it); tools are installed for your whole account by
their own installers; and agents you connect act on this PC, can be wrong, and what they
change is your responsibility.

With Developer mode on, the launcher writes the agent kit, shows the settings below, and adds
**Run in console** to each installed project's menu, and **Launch single-player** to an
installed ROME VI build's menu where its package offers it.

While it is on, games record and send no **gameplay telemetry**: they start with
`ROMEVI_TELEMETRY=0`, and a game playing already hears a change within seconds. Signing out or
losing the developer role ends Developer mode, and recording on servers starts again. The launcher
does not ask to accept the notice on what ROME VI records while Developer mode is on; it does
before the first join without it, and when Developer mode is turned off on a server.

### Launch single-player

The selected build's **⋯** menu › **Launch single-player** (Developer mode, installed ROME VI
builds whose `bin\features.json` says `"single_player": true`). It starts the build's own
runtime as the plain game: `launch.ps1 -SinglePlayer`, so no ROME VI framework
(`framework\romevi-client.dll` is not loaded), no server, no session lease and no free-roam,
just the game's own menu and story. Everything else is the build's Play: the channel's shader
and pipeline cache (`ROMEVI_CACHE_DIR`, so the pipelines Play compiled are reused), `options.ini`
(the intro is skipped unless the build plays it), `settings.ini` with its live changes,
`bindings.ini` and the overlay theme. Mods stay off. The saves are the game's own, in the
package's `data\`, apart from the online ones in `data-online\`, which single player never
touches; the game's settings (`preferences\`) are the same for both. The launcher still starts
it with its private pipe and secret (a link that joins no server and hands out no telemetry
token), and the runtime refuses to start without them. Discord shows the build, not a server.

### Your own build

Under Dev, **Add your own build** picks a game client package on this PC: a folder with
`bin\launch.ps1`, `bin\larp-multiplayer.exe` and `framework\romevi-client.dll`, as a channel's
ZIP holds (choosing its `bin` works too). It lists as **Custom build** and plays like a channel
build (choose a server and Join; its game settings are in the folder's `preferences\`), but from
the folder where it is: nothing is downloaded, installed, updated or uninstalled, and its sessions
are kept on this PC only, never shared. Build again, press Play again. `romevi-client-artifacts`'
`scripts\package-local.ps1` builds such a folder (`package\`) from your checkouts of it and
romevi-server. The build's menu has **Choose another folder…** and **Remove from the list** (the
folder stays). It is listed only while Developer mode is on; the folder is remembered. Turning Developer mode off also turns
agent access off. Agent access saved from before Developer mode existed counts as Developer
mode on. The page and each start's log say it is not an official build; it plays all the same.

### Official builds

The portal signs a manifest of every release: which build it is, its download's SHA-256 and the
SHA-256 of each file inside. The launcher checks it with the keys built into it (`RELEASE_KEYS` in
`src-tauri/src/core/brand.rs`), in two places:

- **Before an install or an update**, of a channel's build and of the launcher itself. A download
  that its manifest does not name, or whose signature is wrong, is refused, and what is installed
  stays. A release without a manifest, or signed with a key this launcher does not know, installs on the
  portal's size and SHA-256, and the log says it can't be confirmed.
- **At each start of a channel's build**, for the programs, libraries and scripts in its package.
  This only tells: the log says that it is an official build, that it can't be confirmed, or which
  files changed. A changed build still starts.

`RELEASE_KEYS` holds public keys, each the `x` of `https://api.romevi.net/api/v1/downloads/keys`. While
the list is empty nothing is confirmed or refused by signature. A new key is added here, and that
launcher published, before the portal starts to sign with it. The private key is the portal's
alone: it never comes near this repository or its CI.

### The anti-cheat

The anti-cheat is a separate program with a license of its own; its source is not public. The launcher
downloads it, starts it beside an online game and carries its messages to the portal
([ANTI-CHEAT.md](ANTI-CHEAT.md)). Developer mode and your own builds run without it, and so does a
launcher you build yourself: the server list and Settings › About say so. Such a game can't join
protected servers.

## The settings

### Logs and builds

| Setting | Saved as | What it does |
| --- | --- | --- |
| Keep every job's log | `keep_log_history` | Each Install, Update, Play and Fix keeps its own log in `logs/history/<slug>/`, the newest 30 per project, besides the last one in `logs/<slug>.log`. |
| Verbose builds and backtraces | `verbose_builds` | Cargo prints every command it runs (`-v`), and a crash prints its whole Rust backtrace (`RUST_BACKTRACE=full`). Logs get much longer. |
| Diagnostics builds | `diagnostics_builds` | Projects that have a diagnostics build (VIctory-NVIDIA and its forks, such as blackbebecomp) are built with `--profile diag --features diagnostics` at the next Install or Update: debug logs, stack dumps and the D3D12 debug layer. Slower to build and to play. Other projects build as before. |
| Switch servers in place | `switch_in_place` | While the game plays on a server, Switch on another one keeps the game running when the game says it can (no streamed files from the server it leaves, no switch under way), instead of closing it and starting it into the new server. The game starts with `ROMEVI_SWITCH_IN_PLACE=1`, so it applies from the next Play. Off by default until the in-game tests of switching pass; a switch in place that fails or takes too long goes on by restart. |
| Logs folder | | Opens `<workspace>/logs`. |

### AI agents

| Setting | What it does |
| --- | --- |
| Let AI agents change builds (`agent_access`) | Agents can always read. With this on, and with a confirmation on each call, they can also apply patches, run Fix and verify, run a project's tests and start a console run. It has its own warning. |
| Agent kit | The folder `<workspace>/agent/`: `romevi-agent.mjs`, `romevi-mcp.mjs`, this guide, `kit.json` (the launcher's program and version) and `skill/romevi/` (the Claude Code skill). Rewritten when the launcher changes. |
| Connect an agent | Copies the command that registers the MCP server with Claude Code or Codex, or the JSON for other clients. See [The MCP server](#the-mcp-server). |
| Claude Code skill | **Install skill** copies `agent/skill/romevi/` to `~/.claude/skills/romevi/`. See [The Claude Code skill](#the-claude-code-skill). |

### Agent runner

| Setting | Saved as | What it does |
| --- | --- | --- |
| Run an agent from here | `agent_runner_on` | Runs Claude Code, Codex CLI or Gemini CLI on a project from the window, each changing step approved there. Needs agent access. See [Agent runner](#agent-runner). |
| Agent | `agent_runner_agent` | Which installed agent runs. |
| Approve every step automatically | `agent_runner_auto_approve` | The launcher approves each step itself. Its own warning, every time it goes on. |

### Runtime

| Setting | What it does |
| --- | --- |
| What builds need on this PC | Checks the runner, graphics layers and libraries builds use here. See [Runtime dependencies](#runtime-dependencies). |
| Console runs | Opens `logs/devrun/`. See [Run in console](#run-in-console). |

### Tools

Recommended and optional tools, each with an Install button (winget on Windows, Homebrew on
macOS, npm for the npm-based ones) or a link to its page where there is no installer. A tool
put on the PATH by its installer needs a new terminal.

| Tier | Tools |
| --- | --- |
| Recommended | Node.js, Python, CMake, Ninja, LLVM (clang, lld), sccache, GitHub CLI, Visual Studio Code |
| Optional | Claude Code, Codex CLI, Gemini CLI, REA, Ghidra, RenderDoc, WinDbg, ProcDump |

Git, Rust and the C++ build tools are in Settings › Game and tools, because players need them
too.

## The workflow

1. **Find** the project and its state.
   `romevi status`, then `romevi project <repo>` (or the agent tool's `status`).
   Note the installed commit, the build profile and whether the clone has local changes.
2. **Reproduce.** Play it, or better, **Run in console** from the project's menu (or
   `romevi dev-run <repo>`): the same command Play uses, with the whole output kept.
   Turn on Diagnostics builds and Verbose builds first for more output, then Update.
3. **Read the logs.**
   - The job: `romevi logs <repo> --tail 400` or `agent log <repo>`.
   - A console run: `agent run-log <repo>`.
   - The game: `agent game-logs <repo>` (VIctory's `play-*.log` and the project's `crashes.log`).
   - The PC: `romevi deps <repo>`.
4. **Patch on a branch** in `repos/<slug>`:
   `git -C repos/<slug> switch -c fix/<short-name>`, make the change, build and test it the
   way the project's CI does (for VIctory forks: `cargo clippy --workspace -- -D warnings`
   and `cargo test --workspace --locked`, or `agent test <repo> --yes --clippy`).
5. **Export and apply.** `agent patch-export <repo> --out <file>` writes the change against
   the built commit to a new file. **Show the patch to the player.** Then
   `agent patch-apply <repo> <file> --yes` applies it to the working tree (no commit).
6. **Fix.** `romevi fix <repo>` (or `agent fix <repo> --yes`) runs Fix and verify, which
   rebuilds and checks the build. Close the launcher window first.
7. **Test.** `romevi harness <repo> --scenario smoke` (or `agent harness <repo> --yes`)
   runs the build headless and gives a verdict: pass, fail or error. Or Play or Run in console
   again, and read the logs again. Compare with step 3. See [Test harness](#test-harness).
8. **Report upstream.** `agent report <repo> --out <file>` writes a Markdown report (build,
   local changes, last job log, game and crash logs), scrubbed. Read it, then open an issue
   or a pull request on the project's own repository. Problems with a project belong to its
   authors; problems with ROME VI belong to ROME VI.

## Run in console

A project's menu › **Run in console** (Developer mode, installed builds). It starts the build
once with exactly the command Play would use, including the Mac runner's wrap, and writes
three files into `<workspace>/logs/devrun/`:

| File | Holds |
| --- | --- |
| `<slug>-<time>.log` | Every line the program printed, written as it comes. Not scrubbed: it stays on this PC. The agent tool scrubs what it prints from it. |
| `<slug>-<time>.ps1` (Windows), `.command` (macOS), `.sh` (Linux) | A script that runs the same command again: the environment the launcher set or removed, the folder, the program and its arguments, with the output through `tee` into `<slug>-<time>.terminal.log`. |
| `<slug>-<time>.json` | The same command (program, arguments, folder, environment, whether it went through the runner), with names and folders scrubbed. For agents and reports. |

The script holds only what the launcher changed. Inherited variables are the terminal's own,
except the ones an AppImage or the launcher puts in its own environment (`PATH`, `APPDIR`,
`LD_LIBRARY_PATH`, the GTK and WebKit ones, `CX_BOTTLE_PATH`…), which are written out too so
the terminal run matches. Variables whose names look secret (`TOKEN`, `SECRET`, `PASSWORD`,
`API_KEY`, `PROXY`, `CREDENTIAL`) are left out, with a comment saying so. Your home folder is
written as `$HOME` or `$env:USERPROFILE`. Read a script before you share it: it still holds
your folder layout.

Running the scripts:

| System | Run | Read the output |
| --- | --- | --- |
| Windows | `powershell -ExecutionPolicy Bypass -File <file>.ps1` | `Get-Content -Wait <file>.log` |
| macOS | Double-click the `.command` (opens Terminal), or `bash <file>.command` | `tail -f <file>.log`, or Console.app |
| Linux | `bash <file>.sh` (it is marked executable) | `tail -f <file>.log`, `less -R <file>.log` |

On macOS and Linux, things to look for in the log:

- **macOS through a runner.** The program is the runner's `wine` (CrossOver or Game Porting
  Toolkit) with the Windows program as an argument; `WINEPREFIX` or `CX_BOTTLE` names the
  bottle. Lines starting `err:` or `fixme:` come from Wine. `WINEDEBUG=+loaddll` (add it to
  the script) shows which DLLs load from where; `D3DM_*` or `MVK_*` lines come from D3DMetal
  or MoltenVK.
- **macOS native.** A crash leaves an `.ips` report in `~/Library/Logs/DiagnosticReports/`.
  `dyld: Library not loaded` means a missing library: run `otool -L` on the program (or
  `romevi deps <repo>`).
- **Linux.** `error while loading shared libraries` names the missing library: run `ldd` on
  the program, or `romevi deps <repo>`. `VK_ERROR_INCOMPATIBLE_DRIVER` or
  `vkCreateInstance failed` means no working Vulkan driver (see below). The launcher runs
  native Linux builds only; it does not start Windows programs through Wine or Proton.

Agents: `romevi dev-run <repo>` or `agent dev-run <repo> --yes` start a run (agent access
on, launcher closed, waits until the program exits); `agent runs <repo>` lists runs;
`agent run-log <repo> [--entry <name>] [--tail <n>]` prints one with its command.

## Test harness

Settings › Developer › **Test harness**. It runs an installed build without you, judges it by a
*scenario* and keeps a *verdict*: pass, fail or error. It is the step after a fix: patch, build
(Fix and verify), harness run, read the verdict. Off by default; while it is off the window
shows only its switch, and the CLI, the agent tool and the MCP server refuse to run it.

A run is a Run in console (the same command Play uses, the output kept in `logs/devrun/`, no
session record) with a watcher. The watcher looks at the game's own start only, not the fixes,
shader steps or warm-up before it. It stops the program (a polite close, then a forced one) when:

- a **fail marker** is seen in the output,
- a **pass marker** is seen and the program has been up for `min_alive_s`, or
- `timeout_s` has passed.

The run plays from the project's saves, as Run in console does. Pick a scenario that does not
need a save you care about.

### Scenarios

| Name | Runs | Passes when |
| --- | --- | --- |
| `boot` | 60 s | The program is still running at 60 s, with no fail marker and no new crash. |
| `smoke` | up to 5 min | The renderer's first frame (`first frame presented`, or its first `fps` line) is seen, with no fail marker and no new crash. |
| `soak` | 10 min (`--minutes N`) | The program stays up the whole time. The verdict has the peak memory and the frame rate. |

On a VIctory build every scenario also fails on these lines: `panicked at`, `0x887A0006`
(device hung), `ERROR.*device lost` and `host GPU device removed`. A `crashes.log` that grew
during the run (`<data>/<title id>/crashes.log`, the only file read there) fails it too.

Your own scenarios go in the project's clone as `.romevi/harness.json`, or in
`<workspace>/harness/*.json` for every project. A later one with the same name replaces an
earlier one (built-in, then the clone's, then the workspace's, files by name). A file holds one
scenario, a list, or `{"scenarios": [...]}`. The launcher has no TOML parser, so they are JSON:

```json
{
  "scenarios": [
    {
      "name": "menu",
      "description": "Reaches the main menu with ray tracing off.",
      "timeout_s": 180,
      "min_alive_s": 20,
      "pass_markers": ["main menu ready"],
      "fail_markers": ["shader compile failed", "ERROR .*pipeline"],
      "env": { "VICTORY_RT": "0", "KLBF_FPS_CAP": "60" },
      "args": ["--strict"]
    }
  ]
}
```

| Field | Needed | Meaning |
| --- | --- | --- |
| `name` | Yes | 1 to 40 of `a-z`, `0-9`, `-`, `_`. |
| `description` | No | One line for the lists. |
| `timeout_s` | Yes | 1 to 86400. The harness stops the program then. |
| `min_alive_s` | No (0) | It must not end on its own before this. Not more than `timeout_s`. A pass marker and exit code 0 before it still pass. |
| `pass_markers` | No | Regexes (Rust `regex`) on output lines, colour codes removed. With any, one must be seen. |
| `fail_markers` | No | Regexes; one seen fails the run and stops it. |
| `env` | No | More switches: `VICTORY_*` and `KLBF_*` only, never `VICTORY_DATA_DIR`, `VICTORY_CACHE_DIR` or `VICTORY_GAME_DIR`. |
| `args` | No | More arguments for the build's `run` command, after the player's own. |

A file with a mistake is skipped; `harness-list` names it and why.

### The verdict

`<workspace>/logs/harness/<slug>-<time>.json`, scrubbed of names and folders, the newest 50 per
project:

| Field | Holds |
| --- | --- |
| `result` | `pass`, `fail` or `error` (the program did not start, the player stopped it). |
| `reasons` | Why it failed, one line each. Empty on a pass. |
| `scenario`, `repo`, `timeout_s`, `min_alive_s` | What ran. |
| `finished_at`, `duration_s` | When it ended (Unix seconds) and how long the program was up. |
| `stopped_by` | `timeout`, `pass_marker`, `fail_marker`, or null when it ended on its own. |
| `exit_code`, `signal` | How it ended (a signal on macOS and Linux). A program the harness stopped ends with a non-zero code; that is not a failure. |
| `markers` | The markers seen: kind, pattern, line and second (the first 20). |
| `peak_ram_bytes`, `peak_vram_bytes` | The most memory the game used (Windows and Linux; not through the Mac runner). |
| `frames` | The renderer's fps lines: count, min, average, max; and the first frame's second. |
| `run_log`, `run_script` | The Run in console log and script of this run. |
| `crashes` | New `crashes.log` lines from this run (the last 40). |
| `commit` | The commit the build was made from (`built-from.txt`). |

### Running it

| From | Run | List scenarios | Verdicts |
| --- | --- | --- | --- |
| The window | Settings › Developer › Test harness: project, scenario, Run | The scenario picker | The last five, each opens its JSON |
| CLI | `romevi harness <repo> [--scenario X] [--minutes N]` | `romevi harness-list <repo>` | `romevi harness-results <repo> [--last N]` |
| Agent tool | `agent harness <repo> --yes [--scenario X] [--minutes N]` | `agent harness-list <repo>` | `agent harness-results <repo> [--last N]` |
| MCP | `harness_run` (`confirm: true`) | `harness_list` | `harness_results` |

A run from the CLI, the agent tool or MCP needs Developer mode, agent access and the test
harness on, and the launcher window closed, like `dev-run`. It waits until the run ends. Exit
codes: `0` pass, `4` fail, `3` error, `1` refused. With `--json` the CLI prints the verdict, its
file and the last 200 log lines. MCP's `harness_run` returns a fail verdict as a normal result.

## Runtime dependencies

Settings › Developer › Runtime › **Check**, `romevi deps [<repo>]` or `agent deps [<repo>]`.
Each part is *found*, *missing* (required) or *not installed* (optional). Given a project, it
also lists the libraries the build's program links (`otool -L` on macOS, `ldd` on Linux) and
which cannot be found. Nothing is installed by the check.

### Windows

| Part | Needed | If missing |
| --- | --- | --- |
| Direct3D 12 (`d3d12.dll`), DXGI (`dxgi.dll`) | Yes | Windows 10 or 11 and a GPU driver with D3D12. Update Windows and the GPU driver. |
| Visual C++ runtime (`vcruntime140.dll`) | Yes | `winget install Microsoft.VCRedist.2015+.x64` |
| Vulkan loader (`vulkan-1.dll`) | No | Comes with the GPU driver. Reinstall the driver if a Vulkan build needs it. |

### macOS

| Part | Needed | If missing |
| --- | --- | --- |
| macOS version | Yes | macOS 13 or later. |
| Rosetta 2 (Apple silicon) | Yes, for Windows builds | `softwareupdate --install-rosetta --agree-to-license` |
| CrossOver, or Wine / Game Porting Toolkit | One of them, for Windows builds | Install CrossOver, or Game Porting Toolkit / Wine (Settings › Game and tools). |
| CrossOver bottles | With CrossOver | Create a bottle in CrossOver. |
| D3DMetal | For D3D12 builds | Comes with CrossOver and Game Porting Toolkit; update them. |
| MoltenVK | For Vulkan builds | `brew install molten-vk`, or CrossOver's own. |
| MetalFX (Streamline files) | No | Only for builds that use MetalFX upscaling. |
| Runner in use | Yes | Pick one in Settings › Game and tools. |

More on macOS (Gatekeeper, signing, the runner) is in [MACOS.md](MACOS.md).

### Linux

| Part | Needed | If missing |
| --- | --- | --- |
| glibc | Yes | The build needs a glibc at least as new as the one it was built against. |
| Vulkan loader (`libvulkan.so.1`) and drivers (ICDs) | Yes | Debian and Ubuntu: `sudo apt install libvulkan1 mesa-vulkan-drivers vulkan-tools`. Fedora: `sudo dnf install vulkan-loader mesa-vulkan-drivers vulkan-tools`. Arch: `sudo pacman -S vulkan-icd-loader vulkan-tools` and your driver (`vulkan-radeon`, `vulkan-intel` or `nvidia-utils`). NVIDIA: the proprietary driver brings its own ICD. |
| vulkaninfo (vulkan-tools) | No | Same packages as above. `vulkaninfo --summary` lists the GPUs Vulkan sees. |
| WebKitGTK 4.1 | Yes, for the launcher | `libwebkit2gtk-4.1-0` (Debian, Ubuntu), `webkit2gtk4.1` (Fedora), `webkit2gtk-4.1` (Arch). Bundled in the AppImage. |
| Wine | No | Not used by the launcher on Linux. |

## The command line (`romevi cli`)

The launcher's own program has a command line. Run it as:

```sh
romevi cli <command> [args] [--json]
```

or as `romevi <command>` through the shim in the agent kit. `--json` prints one JSON
object for programs to read; without it the output is for people. `<repo>` is `owner/name`
or the project's Git URL.

| Command | Changes | What it does |
| --- | --- | --- |
| `help` | No | The commands. |
| `version` | No | The launcher's version. |
| `status` | No | Folders, Developer mode, agent access, projects and builds. |
| `projects [--installed]` | No | The project list, or only the installed ones. |
| `project <repo>` | No | One project: clone, installed commit, build, state. |
| `logs <repo> [--tail N]` | No | The project's last job log, or its last N lines. |
| `deps [<repo>]` | No | Runtime dependencies, and a build's libraries. |
| `snapshot` | No | The whole state the window gets, as JSON. |
| `settings` | No | The saved settings. |
| `install <repo>` | Yes | Install the project. |
| `update <repo>` | Yes | Update it. |
| `play <repo>` | Yes | Play it. |
| `fix <repo>` | Yes | Fix and verify. |
| `dev-run <repo>` | Yes | Run in console. |
| `set <keep_log_history\|verbose_builds\|diagnostics_builds> <true\|false>` | Yes | Change a Developer setting. |
| `harness <repo> [--scenario X] [--minutes N]` | Yes | One test harness run and its verdict. Needs the harness on. Exit 0 pass, 4 fail, 3 error. |
| `harness-list <repo>` | No | The scenarios a project can run. Needs the harness on. |
| `harness-results <repo> [--last N]` | No | The newest verdicts. Needs the harness on. |

The changing commands need Developer mode on, agent access on, and no launcher window
running. Otherwise they refuse and change nothing.

Exit codes: `0` ok, `1` refused, `2` usage error, `3` failure.

The older flags still work: `ROME VI --fix <repo>`, `--dev-run <repo>`,
`--runtime-deps [<repo>]` and `--dump-snapshot`.

## The agent tool

`node <kit>/romevi-agent.mjs <command> [arguments] [--json]` (from a source checkout,
`node scripts/romevi-agent.mjs` or `pnpm agent`). Plain Node.js (22 or later), no
dependencies. Run from the kit, it finds the launcher's program in `kit.json`; from a source
checkout, in `src-tauri/target`.

| Command | Needs | What it does |
| --- | --- | --- |
| `status` | nothing | Folders, Developer mode, agent access, tools, free space, projects, builds. |
| `projects` | nothing | The projects saved in `settings.json`. |
| `doctor` | nothing | Developer tools on this PC and their versions (git, cargo, rustc, rustup, node, cmake, python, REA, agent CLIs). |
| `log <repo> [--entry <name>]` | nothing | The last job's output, or one kept log. |
| `logs <repo>` | nothing | The kept job logs, newest first. |
| `game-logs <repo> [--tail <n>]` | nothing | VIctory's newest `play-*.log` (Windows) and the project's `crashes.log` files. |
| `patch-status <repo>` | nothing | `git status` and diff stat of the clone, and commits since the installed build. |
| `patch-export <repo> --out <file>` | nothing | The clone's changes against the built commit, to a new file. Never overwrites. |
| `report <repo> --out <file>` | nothing | A Markdown debug report for an issue, to a new file. |
| `fix <repo> --yes` | agent access | The launcher's Fix and verify, through its `--fix`. Launcher closed. |
| `patch-apply <repo> <file> --yes` | agent access | `git apply` to the clone's working tree. Never commits. |
| `test <repo> --yes [--clippy]` | agent access | The project's `cargo test --workspace` (and `clippy -D warnings` first) in a separate target folder. |
| `deps [<repo>]` | the launcher's program | Runtime dependencies. |
| `dev-run <repo> --yes` | agent access, launcher closed | Run in console. Waits until the program exits. |
| `runs <repo>` | nothing | The project's console runs, newest first. |
| `run-log <repo> [--entry <name>] [--tail <n>]` | nothing | A console run's output and command. |
| `harness <repo> --yes [--scenario <name>] [--minutes <n>]` | harness and agent access on, launcher closed | One test harness run and its verdict. Exit 0 pass, 4 fail, 3 error. |
| `harness-list <repo>` | the harness on | The scenarios a project can run. |
| `harness-results <repo> [--last <n>]` | the harness on | The newest verdicts. |
| `help` | nothing | This list and the safety rules. |

`patch-apply` refuses paths outside `repos/<slug>`, `.git` paths, symlinks, submodules,
binary changes, non-Git diffs and files over 2 MB, and runs `git apply --check` first.

Exit codes are the same as the CLI's. Errors go to stderr.

## The MCP server

`<kit>/romevi-mcp.mjs` puts the agent tool in front of any MCP client over stdio. Each
tool runs one agent-tool command with `--json`, under the same rules. The changing tools
(`fix`, `patch_apply`, `test`, `dev_run`) also need `confirm: true`, which the client shows to
the player before the call runs.

Tools: `status`, `projects`, `doctor`, `log`, `logs`, `game_logs`, `patch_status`,
`patch_export`, `report`, `patch_apply`, `fix`, `test`, `deps`, `dev_run`, `runs`, `run_log`,
`harness_run` (changing, `confirm: true`), `harness_list`, `harness_results`.

Register it (Settings › Developer › Connect an agent copies these with your kit's path):

| Client | How |
| --- | --- |
| Claude Code | `claude mcp add --transport stdio romevi -- node <kit>/romevi-mcp.mjs` |
| Codex CLI | `codex mcp add romevi -- node <kit>/romevi-mcp.mjs` |
| Cursor | `.cursor/mcp.json` in the project, or `~/.cursor/mcp.json` |
| Gemini CLI | `.gemini/settings.json` in the project, or `~/.gemini/settings.json` |
| Others (opencode and similar) | Their MCP configuration, with the same command |

The JSON for Cursor and Gemini:

```json
{
  "mcpServers": {
    "romevi": { "command": "node", "args": ["<kit>/romevi-mcp.mjs"] }
  }
}
```

On Windows write the path with `\\` or `/` in JSON.

## The Claude Code skill

The skill tells Claude Code when and how to use the tools above: which tool to reach for
(the MCP server first, then the CLI, then the agent tool), the safety rules, the workflow,
and details per system and per project in its `references/` folder.

Install it with Settings › Developer › AI agents › **Install skill**, which copies
`<workspace>/agent/skill/romevi/` to `~/.claude/skills/romevi/` (on Windows,
`%USERPROFILE%\.claude\skills\romevi\`). It replaces only that folder. Or copy the folder
yourself. Claude Code picks it up in its next session. Its source is `skills/romevi/` in
the ROME VI repository.

## Agent runner

Settings › Developer › **Agent runner** runs an agent from inside the launcher, for people who
would rather not open a terminal. It is off by default and needs Developer mode and agent
access (AI agents › Let AI agents change builds).

1. Turn on **Run an agent from here**.
2. Pick the agent. Only the ones on the PATH are listed: Claude Code (`claude`), Codex CLI
   (`codex`), Gemini CLI (`gemini`). None installed: Developer tools installs them. Each agent
   uses its own account and login.
3. Pick an installed project, describe what is wrong, and press **Start**. One run at a time;
   **Stop** ends the agent and every program it started.

The run's stream shows the agent's words, one row per tool call (with its result under it) and
each approval request with **Approve** and **Deny**.

### How a run is started

| Agent | Command (the prompt goes in on standard input, never on the command line) |
| --- | --- |
| Claude Code | `claude -p --output-format stream-json --verbose --mcp-config <run>/mcp.json --strict-mcp-config --append-system-prompt-file <run>/system-prompt.md --permission-mode acceptEdits --allowedTools mcp__romevi__*,Read,Glob,Grep,Edit,Write,Bash(git status/diff/log/show/branch/switch)` |
| Codex CLI | `codex exec --json -C <clone> -s workspace-write -c approval_policy="never" -c mcp_servers.romevi.netmand="node" -c mcp_servers.romevi.args=[...] -c mcp_servers.romevi.env={ROMEVI_APPROVALS=...} -c mcp_servers.romevi.tool_timeout_sec=3600 -` |
| Gemini CLI | `gemini -p ... --output-format stream-json --approval-mode auto_edit --allowed-mcp-server-names romevi`, with `GEMINI_CLI_SYSTEM_SETTINGS_PATH` pointing at a settings file that adds the MCP server |

- The working folder is the project's clone, `<workspace>/repos/<slug>`.
- The MCP server is the agent kit's `romevi-mcp.mjs`, with `ROMEVI_APPROVALS` set to
  `<workspace>/agent/approvals/<run>`.
- The prompt names the project, its clone, a folder for patch files (in the system's temporary
  folder, outside the workspace, as `patch_export` requires), how approvals work, the safety
  rules and the workflow. When Claude Code does not have the skill installed, and always for
  Codex and Gemini, it also carries the skill's `SKILL.md`.
- The whole stream is kept in `<workspace>/logs/agent-runs/<slug>-<stamp>.jsonl`, scrubbed of the
  player's name and folders, with the launcher's own lines (start, requests, answers, end). The
  window keeps the newest 300 events.

### Approvals

With `ROMEVI_APPROVALS` set, the MCP server runs no changing tool (`patch_apply`, `fix`,
`test`, `dev_run`) on the agent's word alone, whatever `confirm` says:

1. It writes `<dir>/<id>.request.json`, `{tool, args, summary, detail}`, beside it first and then
   renamed, so it is never read half-written. `detail` is the patch file's text for
   `patch_apply` (cut at 24 000 characters), and the clone's `patch-status` (local changes and
   commits since the build) for the others, so the player sees what will be built or run.
2. The launcher watches the folder of the run, shows the request, and on Approve or Deny writes
   `<dir>/<id>.response.json`, `{approved, note}`.
3. The server runs the tool (with `--yes`) only if `approved` is true. No answer in 10 minutes
   is a no; a no comes back to the agent as an error that tells it not to try the same call
   again. Both files are then removed.

Without the variable the MCP server behaves as before (`confirm: true` from the client). The
agent tool's own rules still apply after an approval: agent access, the patch checks, the
launcher window closed for `fix` and `dev_run`, and the line in `logs/agent-actions.log`.

### Approve every step automatically

A switch under the agent picker, off by default. Turning it on shows its own warning each time
(`agent-auto-approve`): the agent can change source and run builds and tests without asking, it
can misread the task and break a build, every step is still in `logs/agent-actions.log` and the
run's transcript, and it can be turned off at any time (Stop ends a run at once). Saved as
`agent_runner_auto_approve`.

While it is on, the launcher answers each request itself with `{approved: true, note: "auto"}`;
the request still shows in the stream, marked auto-approved, and the page says "Steps run
without asking". Nothing else is bypassed: Developer mode and agent access are still required,
and turning either off turns auto-approve off too.

### Safety

- The agent runs with the player's account, on their PC. The runner limits what it may do
  without the launcher (Claude Code: reading and editing files in the clone and read-only Git;
  Codex: its `workspace-write` sandbox; Gemini: `auto_edit`), and every change to a build goes
  through an approval.
- Saves are never part of it: the tools refuse `data/`, and the agent is told never to touch it.
- Turning off the runner, agent access or Developer mode stops a run.
- Approving a step is approving what it runs: read the patch, or the clone's changes, first.

## Safety rules

The tools follow these rules, and an agent working by hand must follow them too.

- **Saves.** Never read or write `data/` (saves and profiles). The one exception: the files
  named exactly `crashes.log`, one folder below a project's data folder, which are read
  only. Never read `cache/` or the game's own files.
- **The player decides.** Changes run on the player's PC and are their responsibility. Show
  the patch to the player before applying it or running Fix. Changing commands need agent
  access on, plus `--yes` or `confirm: true`, and the launcher window closed where noted.
- **Redaction.** The tools never print secrets, environment values, the player's name or
  home-folder paths; those show as `<private>`. Logs in `logs/` are scrubbed the same way.
  The console run's live `.log` and its script are not, so read them before you share them.
- **Audit log.** Every changing command (`fix`, `patch-apply`, `test`, `dev-run`, and the
  CLI's changing commands) adds one line to `<workspace>/logs/agent-actions.log`, so the
  player can see what agents did.
- **No shell.** The tools never run a shell or a command taken from their arguments. They run
  only Git, Cargo test and clippy, `--version` checks and the launcher itself.
- **Git.** The tools never commit, push or change Git config. Commit on your branch in
  `repos/<slug>` only when the player asks.
- **Nothing deleted.** The tools never delete files, and `--out` never overwrites.

## Helping blackbebecomp

[blackbebecomp](https://github.com/fxceless/blackbebecomp) is a community project whose
`main` is now a VIctory-NVIDIA fork: Rust 1.98.1, MSVC, Windows with Direct3D 12 and RTX.

It is in neither project tracker. Add it with the launcher's add-a-project dialog
(**Add a build**, then its Git link `https://github.com/fxceless/blackbebecomp`).

| | |
| --- | --- |
| Build | `cargo build --release --locked -p victory` |
| Diagnostics build | `cargo build --profile diag -p victory --features diagnostics` (Diagnostics builds in Settings › Developer does this for you) |
| Play logs | `%LOCALAPPDATA%\victory\logs\play-*.log` (shared by every VIctory build on the PC: check the time) |
| Crashes | `<data>\<titleid>\crashes.log` |
| CI | `cargo clippy --workspace -- -D warnings` and `cargo test --workspace --locked` |

Known problems, where help is most useful:

- The open world runs at 3 to 6 fps.
- Video memory goes over budget.
- Native ray tracing loses the device (`DXGI_ERROR_DEVICE_REMOVED`).
- The first shader warm takes about 20 minutes.
- A process without a window is left running after the game closes.

Its open issues and pull requests were written against the old BBC tree, before `main` became
the VIctory-NVIDIA fork. Check that one still applies to the current code before you work on
it, and say which tree your report is about.

A useful loop for these: turn on Diagnostics builds, Update, Run in console, then read
`run-log` and `game-logs`. For a device removal, add the D3D12 debug layer's output (it is on
in diagnostics builds) and a PIX or Nsight capture. For the leftover process, a dump of it
(`procdump -ma <pid>`) shows which threads are still alive. For the memory budget, a PIX
memory capture or `nvidia-smi --query-gpu=memory.used --format=csv -l 1` while playing.

## Debugging toolbox

### Windows

| Tool | Use |
| --- | --- |
| WER LocalDumps | Full crash dumps for every program, no tool running. Under `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\victory.exe` set `DumpFolder` (REG_EXPAND_SZ, e.g. `%LOCALAPPDATA%\CrashDumps`), `DumpType` = 2 (full) and `DumpCount` (REG_DWORD). Needs admin. |
| ProcDump | `procdump -e -ma -x <dumpdir> victory.exe` starts the program and writes a full dump on an unhandled exception; `procdump -ma <pid>` dumps a running (or hung) process. |
| WinDbg / cdb | `cdb -z <file>.dmp -c "!analyze -v; q"` prints the crash analysis. Point `_NT_SYMBOL_PATH` at the build's `.pdb` folder and `srv*` for Windows' symbols. |
| rust-minidump | `cargo install minidump-stackwalk`, then `minidump-stackwalk <file>.dmp <symbols>`: stacks from a minidump, on any system. |
| PIX | GPU captures and timing for Direct3D 12, and the D3D12 debug layer's messages. |
| Nsight Graphics / Nsight Systems | NVIDIA's frame debugger and system profiler; also reads device-removed (Aftermath) data when the build writes it. |
| RenderDoc | Frame captures for D3D12 and Vulkan. |
| Tracy | Frame profiler, if the build has Tracy zones. |

### macOS

| Tool | Use |
| --- | --- |
| Crash reports | `~/Library/Logs/DiagnosticReports/*.ips` (JSON; Console.app shows them). |
| Wine output | `WINEDEBUG=+loaddll,+seh` (or `-all` to quiet it) in the console run's script. |
| Metal validation | `MTL_DEBUG_LAYER=1` and `MTL_SHADER_VALIDATION=1` in the environment of a native Metal build. |
| MoltenVK | `MVK_CONFIG_LOG_LEVEL=3` for more MoltenVK output. |
| Xcode Instruments | Time Profiler, Metal System Trace, Allocations. |
| lldb | `lldb -- <program>`, or `lldb -c <core>`. |

### Linux

| Tool | Use |
| --- | --- |
| coredumpctl | `coredumpctl list`, `coredumpctl info <pid>`, `coredumpctl gdb <pid>` (systemd-coredump). |
| gdb / lldb | Run or attach; `bt full` for the stack. |
| Vulkan validation layers | `VK_LOADER_LAYERS_ENABLE=*validation` (install `vulkan-validationlayers`); `VK_LOADER_DEBUG=all` shows what the loader finds. |
| MangoHud | `mangohud <program>`: frame time, GPU and CPU load, memory. |
| DXVK | For D3D builds under Wine or Proton outside the launcher: `DXVK_HUD=full`, `DXVK_LOG_PATH=<dir>`. |
| RenderDoc | Vulkan frame captures. |
| Tracy | Frame profiler. |

### Everywhere

| Tool | Use |
| --- | --- |
| `RUST_BACKTRACE=full` | Whole backtraces from Rust panics (Verbose builds sets it). |
| `RUST_LOG=debug` | More output from crates that use `log` or `tracing`. |
| sccache | `RUSTC_WRAPPER=sccache` keeps compiled code between builds, so rebuilding a large fork is much faster. |
| `cargo build --timings` | Where build time goes. |
| `ROMEVI_KEYLOGFILE=<file>` | Set before starting the launcher: it appends the TLS secrets of its QUIC connections to ROME VI servers to that file (NSS key log format), which Wireshark reads to decrypt them. Anyone with the file can read that traffic; leave it unset otherwise. |

## Reverse engineering: REA and Ghidra

Some problems are in code you do not have the source for: a driver, a runtime, a closed
library, or a build whose source is not public. Two optional tools help.

- **REA** ([morluto/rea](https://github.com/morluto/rea), MIT, npm `rea-agents`) is a
  reverse-engineering MCP server for agents: native programs, managed code, web bundles and
  running processes, with evidence attached to each answer. Install it from Settings ›
  Developer › Optional tools (needs Node.js), or run `npx rea-agents mcp`, and register it
  with your agent like any MCP server. Its native analysis uses a disassembler you install
  yourself: Ghidra, Hopper, IDA or Kuna.
- **Ghidra** ([ghidra-sre.org](https://ghidra-sre.org)) is a reverse-engineering suite
  (disassembler, decompiler, scripting). Use it directly, or as REA's backend.

Only analyse programs you are allowed to analyse. ROME VI does not bundle either tool.
