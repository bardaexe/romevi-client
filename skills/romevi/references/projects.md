# Projects

## ROME VI's builds

The library lists ROME VI's channels as `romevi://release`, `romevi://beta`, `romevi://alpha` and,
in Developer mode, `romevi://dev`: each installs its newest game client package from the portal.
Developer mode also lists `romevi://custom`, the developer's own package folder (Builds › Add your
own build; docs/DEVELOPER.md › Your own build), played where it is. To test a game client or
framework change without a release: `romevi-client-artifacts\scripts\package-local.ps1` builds
the package into its `package\` folder, then Play the custom build. Never write to that folder's
program files from the launcher; rebuild with the script instead.

## VIctory-NVIDIA and its forks

A family of VIctory builds for Windows with Direct3D 12 and NVIDIA RTX features.

- Release build: `cargo build --release --locked -p victory`.
- Diagnostics build: `cargo build --profile diag -p victory --features diagnostics`. With
  Settings › Developer › Diagnostics builds on, the launcher builds this at the next Install
  or Update: debug logs, stack dumps, the D3D12 debug layer. Slower to build and to play.
- Play logs: `%LOCALAPPDATA%\victory\logs\play-*.log`, shared by every VIctory build on the
  PC. Check the file's time against the run.
- Crashes: `<data>\<titleid>\crashes.log` (read with `game_logs`; never open other files in
  `data/`).
- In-game settings: F1 opens the menu (mouse and keyboard, key bindings in `bindings.ini`).
- Recent builds load DLLs from a mods folder at start. When debugging a crash, ask whether
  mods are installed and try without them.
- CI usually runs `cargo clippy --workspace -- -D warnings` and
  `cargo test --workspace --locked`. Check the project's own workflow files.

## blackbebecomp

Repository: https://github.com/fxceless/blackbebecomp

- `main` is now a VIctory-NVIDIA fork: Rust 1.98.1, MSVC, Windows/D3D12, RTX.
- Build: `cargo build --release --locked -p victory`, or
  `cargo build --profile diag -p victory --features diagnostics`.
- CI: clippy `-D warnings` and `cargo test --workspace --locked`.
- It is in neither project tracker. To add it, the player uses the launcher's add-a-project
  dialog (**Add a build**) with `https://github.com/fxceless/blackbebecomp`.

### Known problems

| Problem | Where to start |
| --- | --- |
| Open world at 3-6 fps | Profile first (PIX timing capture, Nsight Systems). Check whether it is GPU- or CPU-bound, and whether video memory is over budget (next row). |
| Video memory over budget | `nvidia-smi --query-gpu=memory.used --format=csv -l 1` while playing; PIX memory view; look at texture residency and streaming. |
| Native ray tracing loses the device | `DXGI_ERROR_DEVICE_REMOVED`. Diagnostics build for the D3D12 debug layer; Nsight Aftermath data if the build writes it; GPU-based validation in PIX. |
| A 20-minute shader warm | Expected on first run of a build. Check whether the cache is reused between runs and builds; measure before changing it. |
| A windowless process left after exit | `procdump -ma <pid>` on the leftover process, then the stacks of its live threads (cdb `~*k`). Often a thread not joined at shutdown. |

### Issues and pull requests

Its open issues and pull requests were written against the old BBC tree, before `main`
became the VIctory-NVIDIA fork. Before working on one, check it still applies to the current
code, and say in any report which tree it is about.

### A good loop

1. Diagnostics builds on, Update.
2. `dev_run`, then `run_log` and `game_logs`.
3. Patch on a branch in `repos/<slug>`, `test` with clippy, export, show, apply, `fix`.
4. `report` and open an issue or pull request on fxceless/blackbebecomp, with the player.
