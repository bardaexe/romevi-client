# Test harness

The test harness runs an installed build headless under a *scenario* and writes a
machine-readable *verdict*: `pass`, `fail` or `error`. Use it to check a fix instead of asking
the player to play: patch, build (Fix and verify), harness run, read the verdict.

It needs Developer mode and **Settings › Developer › Test harness** on (saved as `harness_on`).
While it is off every harness command refuses (exit 1). Ask the player to turn it on; never
edit `settings.json` yourself. A run also needs agent access on and the launcher window closed.

## Commands

| Tool | Run | Scenarios | Verdicts |
| --- | --- | --- | --- |
| MCP | `harness_run {repo, scenario?, minutes?, confirm: true}` | `harness_list {repo}` | `harness_results {repo, last?}` |
| CLI | `vilauncher harness <repo> [--scenario X] [--minutes N] --json` | `vilauncher harness-list <repo> --json` | `vilauncher harness-results <repo> [--last N] --json` |
| Agent tool | `agent harness <repo> --yes [--scenario X] [--minutes N] --json` | `agent harness-list <repo> --json` | `agent harness-results <repo> [--last N] --json` |

A run waits until the program ends (60 s for `boot`, up to 5 min for `smoke`, 10 min or
`--minutes` for `soak`). Exit codes: `0` pass, `4` fail, `3` error, `1` refused, `2` usage. MCP's
`harness_run` returns a fail verdict as a normal result, not a tool error.

## Scenarios

| Name | Runs | Passes when |
| --- | --- | --- |
| `boot` (default) | 60 s | Still running at 60 s; no fail marker; no new crash. |
| `smoke` | up to 5 min | The renderer's first frame (or first `fps` line) is seen; no fail marker; no new crash. |
| `soak` | 10 min, or `--minutes N` | Up the whole time. Gives peak memory and frame rate. |

VIctory builds also fail on `panicked at`, `0x887A0006`, `ERROR.*device lost` and
`host GPU device removed`, and on a `crashes.log` that grew during the run.

Custom scenarios: the project's `.vilauncher/harness.json`, or `<workspace>/harness/*.json`.
JSON (not TOML): one scenario, a list, or `{"scenarios": [...]}`, with `name`, `timeout_s`,
`min_alive_s`, `pass_markers`, `fail_markers` (regexes on output lines), `env` (`VICTORY_*` and
`KLBF_*` only) and `args`. A same-named one replaces a built-in. `harness-list` shows skipped
files and why. Writing a scenario into the clone is a change to the player's project: ask first.

## The verdict

```json
{
  "result": "fail",
  "reasons": ["Fail marker /0x887A0006/ at 41 s: host GPU device removed (0x887A0006)"],
  "scenario": "smoke", "repo": "owner/name", "duration_s": 41.2,
  "stopped_by": "fail_marker", "exit_code": 1, "signal": null,
  "markers": [{ "kind": "fail", "pattern": "0x887A0006", "line": "...", "at_s": 41.2 }],
  "peak_ram_bytes": 9123456789, "peak_vram_bytes": 7340032000,
  "frames": { "readings": 7, "fps_min": 12.1, "fps_avg": 24.6, "fps_max": 31.0, "first_frame_s": 18.4 },
  "run_log": "<workspace>/logs/devrun/owner_name-20261201T093012Z.log",
  "run_script": "<workspace>/logs/devrun/owner_name-20261201T093012Z.ps1",
  "crashes": [], "commit": "4f2c9e1..."
}
```

Saved as `<workspace>/logs/harness/<slug>-<time>.json`, scrubbed, the newest 50 per project.
`stopped_by: "timeout"` with a non-zero `exit_code` is normal: the harness closed it. Read
`reasons` first, then `markers`, then `run_log` (with `run_log` / `run-log`) for the context.

## Verifying a fix

1. Before the change, run the scenario that shows the problem and keep its verdict
   (`smoke` for a crash at start, `boot` for an early exit, `soak` for memory or a crash later).
2. Patch on a branch, show the patch, apply it, `fix` (rebuilds).
3. Run the same scenario again. Compare `result`, `reasons`, `peak_*_bytes` and `frames` with
   the first verdict (`harness_results` lists both). Check `commit` is the new build.
4. A pass once is not proof for a flaky crash: run it two or three times, or a `soak`.
5. Tell the player what ran and quote the verdict lines; do not paste `run_log` unedited (it is
   not scrubbed).

The run plays from the project's saves, as Run in console does.
