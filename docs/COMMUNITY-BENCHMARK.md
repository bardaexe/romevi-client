# Community benchmark: design proposal

Status: **approved, being built** (2026-11-30). It describes how VILauncher shares measured play sessions between players without a separate chat server, account system or database, and why the design looks the way it does. Where a detail here and the payload schema (`bench-v1.schema.json`, kept identical in both repos) disagree, the schema wins.

## Summary

- The launcher already measures a session's frame rate on the player's PC from the renderer's own output, and already knows the hardware it runs on. Today that stays on the PC.
- A player can share one session as a **GitHub issue** in a dedicated repo, opened from the launcher the same way **Report to VILauncher** opens one today. The player sees the whole payload and presses Submit on GitHub. The launcher sends nothing itself.
- A GitHub Action validates each submission, keeps one contribution per person, build, PC and configuration, and rebuilds a public `aggregate.json`, served from GitHub Pages. The launcher reads that file the way it reads the project list.
- The result is shown as **distributions per graphics card class** (median frame rate, 1 % low, crash rate, memory, with how many players each comes from), never as a single score. A card class with few players is labelled **early data**, and one with fewer says so.
- Every contribution is a **public issue on the player's account**. The thresholds make a number reliable; they don't make anyone anonymous.
- Identity and moderation are GitHub's: the player's GitHub account, labels, locking and blocking. Players don't need to join anything new.

## What VILauncher shows today

| Shown | Where it comes from | Code |
| --- | --- | --- |
| A build's frame rate, render score, "verified" | The project list (VIPortLive's feed, PortWatch's `tracker.json` as fallback). `verified` is `verification == "portwatch"`. | `src-tauri/src/brand.rs` `PROJECT_SOURCES`, `src-tauri/src/launcher.rs` (tracker parsing) |
| Imported Git repos and ZIPs | No frame rate, no card list, not verified (`fps: None`) | `src-tauri/src/launcher.rs` `import_build_zip` |
| Your frame rate ("personal FPS") | Measured locally from renderer lines `victory_gpu::host: 12.4 fps, 80.5 ms/frame` | `src-tauri/src/play_stats.rs` `renderer_fps` |
| Session report | Average, median, 5 % and 1 % low, time in each band, over every reading after the first 2 minutes (shader compilation). Readings of exactly 60 (a vsync cap) are never dropped here; only the personal average can leave them out. | `src-tauri/src/play_stats.rs` `session_report`, `WARM_UP_SECONDS`, `BANDS` |
| Fit warnings | Detected GPU, RAM, VRAM and commit limit against the memory the author reported | `src/lib/compat.ts`, `src-tauri/src/launcher/reported.rs`, `src-tauri/src/system.rs` |
| Problem reports | A prefilled GitHub issue link (at most 2000 characters, issue #104) plus the full text on the clipboard | `src-tauri/src/report.rs` `LINK_LIMIT` |

So the launcher **depends on PortWatch** for every number another player produced, and has no shared data of its own. Imported builds have none at all.

## Review of PortWatch's Lab

The PortWatch site has a community testing area ("the Lab") that publishes a per-build trial score from testers' reports. Its source is public. A source review (an AI-assisted read of the repository and the live endpoints, **not independently verified by us**, and possibly out of date by the time you read this) found the issues below. They are listed as classes of problem to learn from, not as instructions, and are reported here to explain the choices further down. The Lab's maintainers can judge them better than we can.

Findings A, B, H, J and K were re-checked against PortWatch's source on 2026-11-30 and still hold. L is partly out of date: a report that hits the card's limit now sets an "at least" floor instead of being dropped.

### How it works, briefly

- Testers sign in with Fluxer (a chat service) and must be members of the Lab's server.
- A web form collects the tester's GPU, CPU and RAM from dropdowns, typed frame rates, memory use, crash counts and ratings. A frame-time log or DxDiag file can fill some fields, but is parsed in the browser and only derived numbers are sent.
- Evidence levels (none, a 4K screenshot posted in a chat channel, a frame-time log, staff-checked) multiply a report's weight.
- An hourly job exports reports, fits a hardware-normalised model, scores each tester's reliability by how close they are to consensus, and publishes a percentage score per build.

### Findings

| # | Finding | Why it matters |
| --- | --- | --- |
| A | The frame-time "log" evidence is a set of numbers the browser sends, not a file the server sees. The server doesn't check that the numbers agree with each other, and prefers them over the typed average. | The highest-weight evidence is self-asserted. |
| B | The frame-generation refusal can't fire from the form, which always sends "none". The remaining check relies on the self-asserted log. | A key fairness rule is effectively unenforced. |
| C | Screenshot evidence is checked by metadata only (channel, author, 4K size, time), never by content. | Any 4K image passes. |
| D | Hardware is chosen from dropdowns. The score normalises frame rate by the claimed card, so claiming a weaker card inflates the number. | The model amplifies a false claim. |
| E | Rate limits and step thresholds count accounts, and a new account costs one server join. Several low-weight accounts can satisfy "at least N testers" rules. | Cheap sock puppets. |
| F | Automatic flagging removes points but not a report's influence on the score. Resubmitting a slightly changed report clears the flag. | Flags are cosmetic. |
| G | Reliability, bonuses and corrections are fitted and judged on the same data, against consensus. | A systematically wrong majority is invisible, and a correct outlier is penalised. |
| H | When ray-traced and non-ray-traced results tie, the published mode is "on", even when most testers ran "off". | The headline can come from the minority's reports. |
| I | A build that clearly runs but lacks enough weighted evidence shows **0 %** instead of "not enough data". | Missing data reads as failure. |
| J | Reports halve in weight every 2 days within a 30-day window. | The "score" is a rolling few-day snapshot, and early data dominates a build's reputation. |
| K | Session length is capped at 4 hours and crashes at 30 per report. | Long-session instability is under-reported. |
| L | Memory use is scored as "less is better", and reports that hit the card's limit were dropped from the measurement (now an "at least" floor, see above). | The most demanding, most informative reports lose their real value. |
| M | One hardware group (one vendor or one card) can confirm a progress step for the whole build. | Small cohorts set the global result. |
| N | Web hardening gaps: no CSP or HSTS, a 30-day session with no server-side revocation, a single unscoped admin token, public endpoints that list recent reports with GPU, CPU and time, and some missing lower bounds on numbers. | Security and privacy exposure beyond the scoring. |

### What it does well

Worth keeping in mind, because several ideas are good and we reuse them. Only the ideas: PortWatch's repository has no licence, so none of its code is copied.

- Physically impossible reports are refused by the same module that scores them.
- Medians, Huber weighting and publication thresholds keep a handful of wild reports from setting a number.
- One vote per tester per mode, and identical copies collapse.
- New accounts ramp up instead of being zeroed.
- DxDiag and log files never leave the tester's PC.
- The method is public and the engine is one reusable file.

The weak points are the **self-asserted inputs**: typed numbers, dropdown hardware, screenshot pixels and log summaries. The statistics are mostly fine. That is the part VILauncher can do differently, because it runs the build itself.

## Goals

1. Shared frame-rate, stability and memory data for **every build the launcher can run**, including imported repos and ZIPs.
2. **Measured, not typed.** Nothing in a submission is chosen by the player except whether to send it.
3. **No new account or service** for players. A GitHub account, which issue reporting already uses, is enough.
4. Results that **don't hide missing data** and don't collapse different configurations into one number.
5. **Reproducible**: anyone can rebuild the published numbers from the published contributions.
6. Opt-in, with the exact payload visible before sending.

## Non-goals

- Proving a submission is honest. VILauncher is open source and runs on the player's PC, so any client can be modified and any payload typed by hand. No PC launcher can attest otherwise without anti-cheat, which we won't ship. The design **limits how much one person can move a result and makes manipulation visible**. It doesn't claim to prevent it.
- A ranking or "recommended builds" list. The README's stance stands: these projects are too new for reports to rank them.
- Replacing PortWatch's numbers on day one. Community numbers are shown next to them until there is enough data.
- Points, levels or other gamification. Rewards invite gaming.

## Design

### 1. What the launcher measures

At the end of a session (`play_stats::Session` dropping), the launcher keeps a structured record. Today `session_report` formats a string. It would instead return the fields and format them separately.

| Field | Source | Notes |
| --- | --- | --- |
| Build identity | Git commit hash of the installed copy, or SHA-256 of the imported ZIP | See "Build identity" below |
| Project key | The tracker's repo (`owner/name`), or a hash for a private or local repo | |
| GPU | Detected main card's model and vendor (`compat.ts` `mainGpu`, `system.rs`) | Model name only |
| VRAM, RAM | Detected, rounded to whole GB | The *By PC spec* overrides are not sent, since they are typed |
| CPU | Detected model string | No serials |
| OS | `windows` / `macos` / `linux`, and whether a compatibility runner was used (macOS) | Results under CrossOver or Wine are a different population |
| Launch configuration | The preset and flags the launcher actually started the build with: ray tracing, upscaler, frame generation, resolution where the launcher sets it | Only what the launcher controls. A setting changed inside the game's own menu is unknown and reported as such. |
| Frame rate | Reading count; time of first and last reading; average, median, 5 % low, 1 % low; share of readings per band | The same statistics as today's session report, after the 2-minute warm-up |
| Stability | Session length (not capped); whether the build exited normally or crashed (exit code) | |
| Memory | Peak RAM of the build's process; peak VRAM where the platform exposes it per process; whether it reached about the card's limit | VRAM per process is available on Windows (GPU process memory counters, approximate). Elsewhere it is omitted, not guessed. |
| Build telemetry | What the build prints: renderer version, time to first frame, the launcher's shader prep before Play, pipelines made, loaded from cache and refused (`0x8007000E`), pipeline-library rejections, memory-guard warnings, device-removed counts, frame-rate dips after warm-up | Each value is null when the build doesn't print it |
| Diagnostics | Ids of the known problems that fired, the Fix and verify fixes applied this session, the Agility SDK version, how many `VICTORY_` / `KLBF_` switches the launcher set | Ids and counts only, no log text |
| Launcher version | `CARGO_PKG_VERSION` | Lets a parser bug be excluded later |

What these numbers are and aren't, stated in the UI and the dataset's README: the renderer prints a **reading every so often**, each an average over its interval. "1 % low" here is the 1 % low **of readings**, not of individual frames, so it is smoother than a frame-time tool's 1 % low. That's fine as long as every contribution is measured the same way, which this design guarantees, and as long as the two are never compared.

Only builds whose renderer prints `victory_gpu::host … fps, … ms/frame` lines produce readings today. Other builds can still share stability and memory, and show "frame rate not measured". Supporting another renderer means adding its line format to `renderer_fps`, not changing this design.

### 2. Build identity

- **Git builds**: the commit hash the launcher built. Two players on the same commit are in the same bucket, whichever fork or folder they used.
- **ZIP builds**: SHA-256 of the archive as imported. The same ZIP shared on a forum aggregates across everyone who imported it, even when it isn't listed anywhere.
- **Private or local repos**: the repo URL is sent only as a salted hash. A bucket is published with a readable name only once it is listed in the tracker or reaches the publication threshold.

Results are grouped **per build commit**. The launcher's view rolls up the latest commits of a project and labels which commits a number comes from. There is no time decay: a commit's data stays valid because the commit doesn't change (fixes J).

### 3. Submitting: a GitHub issue, opened by the player

At the end of a session with readings, the session summary gains **Share this session…** (off by default, with a setting to never ask). It opens a dialog that:

1. shows the exact payload, formatted, with a plain-language list of what's in it and a line saying the issue is **public and tied to your GitHub account**;
2. on **Open on GitHub**, copies the payload to the clipboard and opens a prefilled issue in the benchmark repo (`dazacode/vilauncher-bench`), using the same opener and link rules as `report.rs`.

The link must stay within `report::LINK_LIMIT` (2000 encoded characters, issue #104). The payload is compact, single-line JSON with short keys. With build telemetry and diagnostics a long one can pass the limit; the link then leaves the payload out and the issue form asks the player to paste it from the clipboard, the same fallback problem reports use since #109. A unit test covers both cases.

The dialog can also **save the session's log**, scrubbed like a problem report, for the player to drag into the issue's optional log field. The launcher can't attach a file to an issue itself. The Action reads only `github.com/user-attachments/` links up to 5 MB, refuses the submission (saying why) if it finds a home folder, a user name, a MAC or IP address or a serial-like id, and never commits the log's text.

A separate repo keeps VILauncher's own issue tracker for problems. Its issue form only accepts the `bench` template, and blank issues are off.

Example payload (illustrative, fields as above):

```json
{"v":1,"lv":"1.3.0","p":"owner/repo","b":"git:3f9c2e1","os":"windows","run":null,
 "gpu":"NVIDIA GeForce RTX 4070","vram":12,"ram":32,"cpu":"AMD Ryzen 7 5800X3D",
 "cfg":{"rt":false,"up":"dlss-q","fg":false,"preset":"balanced"},
 "fps":{"n":1420,"t0":121,"t1":1544,"avg":47.2,"med":48.0,"p5":31.5,"p1":22.0,
        "bands":[38,55,5,2,0,0]},
 "len":1544,"exit":"ok","mem":{"ram":11.4,"vram":9.8,"vlim":false},
 "tel":{"ttff":41.0,"pmade":212,"ploaded":1980,"prefused":0,"devrm":0,"dips":2},
 "diag":{"kp":[],"fix":[],"sw":3},"log":false}
```

### 4. Ingesting: a GitHub Action in the benchmark repo

On `issues: opened`, serialised with a `concurrency` group:

1. **Identity from GitHub, not the body.** The submitter is `github.event.issue.user` (numeric id). The account's creation date comes from the API. Accounts younger than a threshold (proposed: 30 days) are refused with a comment explaining why.
2. **Parse and validate** against the schema, a JSON Schema file kept identical in the launcher repo, with shared valid and invalid fixtures that both test suites run. Refused outright:
   - unknown version or fields out of range (negative, non-finite, more VRAM used than the card has, RAM used beyond RAM plus a margin);
   - statistics that don't agree: `p1 ≤ p5 ≤ med`, `avg` within the histogram's bounds, bands summing to 100 ± 1, a reading count consistent with `t1 − t0` and the renderer's known reading interval (see "Open questions");
   - frame generation on: kept, but in its own bucket, never mixed with native results (fixes B).
3. **One contribution per (account, build, GPU model, configuration).** A new submission replaces the account's previous one for that key. An **excluded** contribution stays excluded: resubmitting doesn't clear it (fixes F).
4. **Store** the contribution in `data/contributions/<project>/<build>.jsonl` under the numeric account id only (never the login), with the issue number and the payload. The issue stays the audit trail, and GitHub records any edit to its body. Only the body as it was **opened** is used. Later edits aren't re-read.
5. **Reply and close**: a comment saying accepted (and which bucket) or refused (and why), then the issue is closed and locked.

The Action's `GITHUB_TOKEN` is the only credential, scoped to that repo. There is no server, no session cookie and no admin token (avoids N). The workflow is hardened: the issue body reaches its scripts only through `env:`, never pasted into a shell or evaluated; the default token is read-only and the job asks for `issues: write` and `contents: write` only (plus `pages: write` and `id-token: write` to deploy Pages); every action is pinned by commit SHA.

### 5. Aggregating

A deterministic script (run by the same Action after each ingest, and runnable locally) rebuilds `data/aggregate.json` from the contribution files and deploys it to `https://dazacode.github.io/vilauncher-bench/aggregate.json`:

- **Buckets**: project → build commit → configuration (ray tracing, upscaler, frame generation, compatibility runner) → GPU class.
- **GPU class**: the GPU model, rolled up to a tier (for example "RTX 4070 class") when a model has too few contributors. The tier table is a reviewed file in the repo.
- **Statistics per bucket**: median and interquartile range of the contributors' median frame rate; median of their 1 % lows; crashes per hour pooled over **uncapped** session time (fixes K); median and 90th percentile of peak RAM and VRAM, with the share of sessions that reached the card's limit kept as its own number rather than dropped (fixes L).
- **Weights**: every contributor counts once, with equal weight. No reliability score is fitted against consensus (fixes G). Outliers are handled by medians and quantiles, not by penalising people.
- **Publication levels**: under 2 distinct accounts a bucket publishes only its count, and the launcher shows **not enough data yet** (fixes I). From 2 accounts its numbers are published as **early data**. With **5 distinct accounts on at least 3 distinct PCs** (GPU, CPU and RAM triple) they are full results. This is a **reliability floor, not anonymity**: every contribution is already a public issue tied to a GitHub account, and the launcher and the repo's README say so.
- **Telemetry and diagnostics**: per bucket, the median time to first frame and pipeline-cache hit rate, the share of sessions with refused pipelines, device-removed events and dips per hour, and the share of contributors each known problem fired for.
- **No cross-group confirmation**: a result for one GPU class says nothing about another (fixes M). There is no global "playable" verdict to confirm.
- **No headline mode**: ray tracing on and off, frame generation on and off, are separate rows. Nothing picks one to represent the build (fixes H).
- **No hardware normalisation**: numbers stay on the card they were measured on, so a wrong card can't be "corrected" into a better number (fixes D). Comparing across cards is left to the reader, with the card next to each row.

The published file has no account ids, no logins, no issue numbers and no times. Contribution files (with numeric account ids, as GitHub already shows them on the issue) stay in the repo for reproducibility.

### 6. Showing it in the launcher

- `brand.rs` gets a source for `aggregate.json` next to `PROJECT_SOURCES`, with the same proxy setting. It is read from GitHub Pages, not `raw.githubusercontent.com`, which limits anonymous requests since 2025: at most every 6 hours, with `If-None-Match`, falling back to the cached copy.
- The project's detail view shows **Players with a card like yours**: the bucket matching the player's GPU class and the configuration they last launched, with n, median, 1 % low, crashes per hour and memory, plus the commits it covers. Other GPU classes are one click away.
- PortWatch's numbers stay where they are, labelled as the tracker's. Nothing in the list sorts by community numbers until the data is broad enough (non-goal: ranking).
- Imported builds get the same view when their ZIP hash or commit has a published bucket.
- All new text goes through `t` / `<Trans>` with every language translated (docs/I18N.md), and `src/dev/mock.ts` and `src/lib/types.ts` move in step.

### 7. Moderation

All of it with tools the repo already has:

| Action | How |
| --- | --- |
| Exclude one contribution | Add the `exclude` label to its issue. The Action removes the contribution and records the exclusion, so a resubmission stays out. |
| Exclude a person | Block them from the repo, and an `exclude-user` entry in a reviewed file removes their past contributions. |
| Exclude a launcher version | A reviewed file listing versions whose measurement was wrong (a parser bug). |
| Review | Every change to the exclusion files is a pull request. Every accepted contribution links to its issue. |

There are no strikes, roles, points or bots beyond the one Action.

## Threat model

| Threat | Handling | Remaining risk |
| --- | --- | --- |
| Typed or invented frame rates (A) | Nothing is typed. The launcher measures and the server checks internal consistency. | A modified launcher or hand-written payload with consistent numbers passes. Limited by one vote per key and equal weights. |
| Frame generation hidden (B) | The launcher reports the flag it launched with, and frame generation results are a separate bucket. | A setting changed inside the game's own menu is invisible to the launcher, so it's reported as unknown when the build has such a menu. |
| Fake evidence (C) | No screenshots or "evidence levels". Every contribution is the same kind and weight. | None specific. |
| Claimed hardware (D) | Hardware is detected, and numbers aren't normalised across cards. | A modified client can claim any card. That moves only that card's bucket, by one vote. |
| Sock puppets (E) | GitHub accounts with a minimum age; thresholds count distinct accounts **and** distinct PCs; everything is public and linked to accounts. | Several aged accounts with matching fake PCs can push a small bucket, and two can set early data, which is why it's labelled early. Visible n and public contributions make it noticeable and reversible. |
| Flag laundering (F) | Exclusion keys survive resubmission. | None specific. |
| Wrong majority (G) | No reliability scoring against consensus; medians per bucket. | A wrong majority still shapes the median, but nobody correct is penalised. |
| Mode mix-ups, 0 % for no data (H, I) | Separate rows per configuration, "not enough data" state. | None specific. |
| Stale or decaying data (J) | Per commit, no decay. | An old commit's numbers stay visible, labelled with the commit. |
| Truncation (K, L) | No caps; limit hits counted, not dropped. | None specific. |
| Spam in the issue tracker | Separate repo, template-only issue form, account age gate, GitHub's own spam handling. | A burst of junk issues is closed by the Action but still shows up as notifications. |
| Web attack surface (N) | No server, cookies, sessions or admin tokens. Only a repo-scoped Action token. | GitHub Actions supply chain: pin actions by commit hash. |

## Privacy

- **Opt-in per session.** Nothing is sent unless the player opens the issue and presses Submit on GitHub.
- **The issue is public and carries the player's GitHub name.** The dialog says so before anything opens.
- **Coarse hardware only**: GPU and CPU model names, the driver version, RAM and VRAM in whole GB, the OS family and build. No serial numbers, driver paths, hostnames, user names or folders. The payload goes through `report::scrub` with the same private list as problem reports, as a last guard.
- **Logs only by hand.** The payload holds no log text. A saved, scrubbed log reaches the issue only if the player drags it in, and the Action refuses one that still looks private.
- **The published aggregate has no identities or times**, and a bucket under 2 accounts publishes only its count. There's no "recent reports" feed (avoids the part of N about watching individuals).
- **Private repos** are hashed until they are listed or reach the threshold.
- **Deletion**: a player can ask for their contributions to be removed (an issue in the same repo, or the `exclude-user` path). The aggregate is rebuilt without them.

## Open questions

1. **Reading interval.** The consistency check needs the renderer's reading interval. It should be measured on the current VIctory builds and recorded per renderer version.
2. **Account age threshold.** 30 days is a guess. Too strict loses real players with new accounts. Too loose makes sock puppets cheaper.
3. **Publication threshold.** 5 accounts on 3 PCs is a guess at when a median stops moving with one more vote; it protects nobody's identity, since contributions are public. The early level from 2 accounts keeps a small player base from seeing "not enough data" everywhere. The brigade simulation should check both numbers.
4. **GPU tiers.** Who maintains the model → tier table, and how often.
5. **In-game settings.** Builds with their own settings menu (the F1 menu on VIctory builds) can change ray tracing or upscaling after launch. The launcher reads that menu's saved file before Play today. Reading it again at the end of a session would let the payload say what was actually used.
6. **One-click sharing later.** A GitHub App with `issues: write` on the benchmark repo only, through the device flow, could remove the browser round trip. It isn't needed for the first version, and it adds a token on the player's PC.
7. **Upstreaming.** If the aggregate proves useful, offering it to VIPortLive and PortWatch as an extra source is better than competing with them.

## Rollout

Each phase is a separate pull request and is useful alone.

| Phase | Change | Files |
| --- | --- | --- |
| 1. Structured sessions | `session_report` returns data, not a string. The session record gains build identity, launch configuration, uncapped length, exit status, peak memory, build telemetry and diagnostics. Today's text summary is formatted from it, unchanged. | `src-tauri/src/play_stats.rs`, `src-tauri/src/launcher.rs`, `src-tauri/src/platform/*` (process memory) |
| 2. Benchmark repo | Issue form, schema, shared fixtures, ingest Action, log scan, aggregation script, Pages deploy, exclusion files, README describing the method. Tests with fixed contributions → fixed aggregate. | new repo `vilauncher-bench` |
| 3. Share button | Payload builder, link within `LINK_LIMIT`, clipboard fallback, dialog with the payload and the privacy line, setting to never ask. Translations in every language. | new `src-tauri/src/bench.rs`, `src-tauri/src/report.rs` (shared opener), UI, `src/i18n/messages/*`, `src/lib/types.ts`, `src/dev/mock.ts` |
| 4. Showing results | Fetch and cache `aggregate.json` from Pages, a "Players with a card like yours" panel, early-data and not-enough-data states. | `src-tauri/src/brand.rs`, `src-tauri/src/launcher/view.rs`, UI, i18n |

## Testing

- **Launcher**: unit tests for the structured session (warm-up, bands, lows, uncapped length), the payload's fields and scrubbing, and a worst-case link length against `LINK_LIMIT`. They're part of `cargo test`, so they run on all three systems in CI.
- **Validator**: table tests for each refusal (out of range, inconsistent statistics, unknown version), shared between the launcher and the Action.
- **Aggregation**: fixed contribution files → a checked-in expected `aggregate.json`. Cases cover one-vote replacement, exclusions surviving resubmission, threshold behaviour, separate configuration rows and limit hits being counted.
- **Brigade simulation**: a script that adds N synthetic accounts to a bucket and reports how far the published median moves. It's used to choose the thresholds in "Open questions" with numbers rather than guesses.
