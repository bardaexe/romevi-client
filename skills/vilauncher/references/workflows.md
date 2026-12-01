# Workflows

Commands below use the MCP tool name; the CLI or agent tool works the same way
(`game_logs` is `game-logs` on the command line).

## Before anything

1. `status`: workspace, Developer mode, agent access, projects, builds.
2. Ask the player which project and what they saw (error text, when, what they did).
3. `patch_status <repo>`: is the clone already changed? Never overwrite the player's own
   changes. If the clone is dirty, ask first.

## The build fails (Install, Update, Fix)

1. `log <repo>`: find the first error, not the last. Cargo prints `error[E....]` or
   `error: could not compile`. Linker errors (`LNK`, `ld:`) usually mean a missing tool or
   library: `doctor` and `deps`.
2. Common causes: a Rust version the project pins (`rust-toolchain.toml`), missing MSVC
   build tools on Windows, missing Xcode Command Line Tools on macOS, a missing system
   library on Linux (`pkg-config` errors), out of disk (`status` shows free space), a
   network failure fetching crates.
3. If the fix is in the project's code, patch it (below). If it is the PC, tell the player
   what to install (Settings › Game and tools for Git, Rust and build tools).

## The game crashes or will not start

1. Ask the player to turn on Diagnostics builds and Verbose builds, then update (or
   `vilauncher set diagnostics_builds true` and `vilauncher update <repo>` with their yes).
2. `dev_run <repo>` (confirm), then `run_log <repo>`. Look at the last 50 lines first.
3. `game_logs <repo>`: VIctory's `play-*.log` (shared by every VIctory build: check the
   time) and `crashes.log` (stack frames, last debug output).
4. `deps <repo>`: missing runtime parts or libraries.
5. For a native crash without a useful log, get a dump (see platforms.md) and its stack.

## The game runs slowly

1. Get numbers: the game's own frame stats if it has them, MangoHud on Linux, PIX or Nsight
   on Windows. Note resolution, settings, GPU and driver.
2. Video memory over budget shows as sudden drops and stutter; watch
   `nvidia-smi --query-gpu=memory.used --format=csv -l 1` while playing.
3. First runs warm shaders; do not judge speed until the warm is done.
4. Profile before you change code. A patch that "should be faster" needs a measurement.

## Making and applying a patch

1. `git -C <workspace>/repos/<slug> switch -c fix/<short-name>`.
2. Make the smallest change that fixes the problem. Follow the project's style.
3. Check it like the project's CI: `test <repo>` with `clippy: true` (confirm), or in the
   clone `cargo clippy --workspace -- -D warnings` and `cargo test --workspace --locked`
   with your own `--target-dir` (never the launcher's).
4. `patch_export <repo>` with a new `out` file.
5. **Show the patch to the player**: the diff, what it changes, why, and any risk. Wait for
   a yes.
6. `patch_apply <repo>` with that file and `confirm: true`.
7. `fix <repo>` with `confirm: true` (launcher closed). It rebuilds and verifies.
8. `dev_run` or ask the player to play; compare logs with before.
9. Undo if needed: `git -C <clone> checkout -- .` only with the player's yes, then `fix`.

## Reporting upstream

1. `report <repo>` with a new `out` file. Read it all: it is scrubbed, but check anyway.
2. Find the project's repository (the `repo` itself) and check open issues for the same
   problem.
3. Write: what happens, steps, expected, the build (commit, profile), system and GPU, the
   relevant log lines, and the patch if there is one. Keep it short.
4. The player opens the issue or pull request, or asks you to with `gh` under their account.
   Never post without their yes.
5. A problem with VILauncher itself goes to VILauncher's repository; with the project list,
   to VIPortLive.
