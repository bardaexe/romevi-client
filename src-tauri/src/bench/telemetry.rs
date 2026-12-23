// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Build telemetry for the community benchmark (bench-v2 `tel` and `diag`): the game's own
//! output, read line by line while it plays, and what the launcher did before it started,
//! turned into a few counts and ids. No line, path, name or hash leaves this module: only
//! numbers, fixed ids and an Agility SDK version made of digits and dots.
//!
//! The parser is streaming and tolerant. It strips colour codes, ignores every line it does not
//! know, never panics, and keeps a bounded amount: per-process counters (at most 16 processes)
//! and at most [`KEPT_LINES`] lines that named a known problem. The readings and `dips` are play_stats.rs's.
//!
//! # What the renderers print (researched 2026-11-29)
//!
//! Sources: Marvisak/VIctory and trustno1-coder/VIctory-NVIDIA (`crates/victory-gpu`), the logs
//! in this repo's issues #66 and #101, and the fixtures in diagnose.rs. Lines are tracing's
//! default format, `<time>  INFO <target>: <message> key=value ...`, with colour codes when the
//! game writes to a console (`\x1b[2m<target>\x1b[0m\x1b[2m:\x1b[0m`, field names in
//! `\x1b[3m...\x1b[0m`).
//!
//! - Frame rate, `victory_gpu::host` (host.rs, `Stats::frame`); ROME VI's runtime prints the same
//!   as `larp_gpu::host`, and none of the lines below, so its counts stay unknown:
//!   `12.4 fps, 80.5 ms/frame (42.2 preparing: copies …), 1 draws/frame, …`. Printed at the
//!   first present at least **5 s** after the last one (`logged.elapsed() >= 5 s`), so the
//!   interval is 5 s while frames come and longer when a frame stalls. Issue #101 measured 98
//!   readings in 8 min (4.9 s with the start). Parsed by [`play_stats::renderer_fps`].
//! - First frame, VIctory-NVIDIA only: `INFO victory_gpu::host: first frame presented ms=41234`,
//!   milliseconds since the process was created (GetProcessTimes). Upstream prints nothing, so
//!   `ttff` falls back to the time of the first reading (an upper bound, about 5 s late).
//! - Pipeline library (pipeline/library.rs), once at the end of a run that saves it:
//!   `host pipeline library saved bytes=8076908 early=… made=413 loaded=407 started_early=…`.
//!   `made` and `loaded` count since the process started. A run that crashes prints none.
//!   On a blob the driver refuses: `host pipeline library rejected; starting an empty one
//!   error=…` (once per start).
//! - Refused pipelines, `WARN victory_gpu::pipeline::refused` (NVIDIA): `host pipeline failed
//!   (logged once per key) key=… stage="compute" hr=0x8007000e … reason="compute 0x8007000e"`,
//!   and a running summary `pipeline failures: 1137 host pipelines failed (1137 compute
//!   0x8007000e), 0 shaders do not translate`. 0x8007000E is E_OUTOFMEMORY (commit ran out).
//! - Memory guard, `WARN victory_gpu::memguard` (NVIDIA): `memory guard: a compile is put off
//!   (it is made again later; the process goes on) what=… so_far=1024 free_physical_mb=1664
//!   free_commit_mb=1765 reason=…`. Logged at the 1st put-off and every power of two after, so
//!   the count is the largest `so_far`, not the number of lines.
//! - Device removed (issue #101): `ERROR victory_gpu::host: host GPU device removed after 11
//!   submissions …(0x887A0007)` then `VIctory: host GPU failure: …` on stderr, several lines for
//!   one loss. The process cannot go on after it, so it is counted once per process.
//! - Agility SDK, VIctory-NVIDIA `apps/victory/src/main.rs`, on stdout before the renderer:
//!   `<path>\D3D12\D3D12Core.dll is the D3D12 Agility SDK 1.618: asking Windows for that
//!   version.` (not printed for 614), or `… is not a D3D12 Agility SDK runtime Windows can use:
//!   Windows' own is used.` Only the `1.<n>` is read; the path is never kept.
//! - Per-frame summaries every 5 s (`victory_gpu::list::thin`, `victory_gpu::queue::behind`,
//!   `victory_gpu::shadow`, …) and `victory_gpu::pipeline: shader translated stage=… hash=…`
//!   (thousands while shaders translate): known, ignored.
//! - `XMemVirtualAlloc refused … (os error 8)`, `VIctory: unhandled exception 0x80000003 at …`:
//!   read through diagnose.rs's own matching (`kp`), not here.
//! - Renderer version: no build prints one (Cargo's version is 0.1.0 everywhere and is never
//!   logged), so `rv` stays null until one does.
//!
//! The launcher's own steps before Play (`victory shaders`, `victory warm`, the player's
//! warm-up) are timed by launcher.rs and handed in as `shp`.

use crate::bench::play_stats::renderer_fps;
use crate::bench::session_record::{Diag, Telemetry};
use crate::fix::diagnose;
use std::borrow::Cow;
use std::collections::BTreeSet;

/// The parser's version, raised when what a count means changes. bench-v2 has no field for it
/// (the launcher's version names it); the job log's telemetry line carries it.
pub(crate) const PARSER: u32 = 1;
/// The longest part of a line that is read.
const LINE_BYTES: usize = 8 * 1024;
/// The most lines kept for the known-problem check at the end.
const KEPT_LINES: usize = 32;
/// The most processes counted (the F1 menu restarts the game at most 3 times).
const PROCESSES: usize = 16;
/// bench-v2's limits on `diag.kp` and `diag.fix`.
const IDS: usize = 16;
const ID_CHARS: usize = 64;
/// Milliseconds in a second.
const MS_PER_SEC: f64 = 1000.0;
/// Times are given to a tenth of a second: this many parts to one.
const TENTHS: f64 = 10.0;
/// A `u64` has at most this many digits.
const U64_MAX_DIGITS: usize = 20;
/// The shortest Agility SDK version (`1.6`), in characters.
const AGILITY_VERSION_MIN: usize = 3;
/// The longest Agility SDK version, in characters.
const AGILITY_VERSION_MAX: usize = 16;
/// The most digits of one part of an Agility SDK version.
const VERSION_PART_MAX_DIGITS: usize = 5;

/// What the launcher knows when the game starts.
#[derive(Clone, Debug, Default)]
pub(crate) struct Context {
    /// The project's folder slug (`owner_repo`), for the known-problem manifest.
    pub slug: String,
    /// The first card's maker (`nvidia`, `amd`, `intel`).
    pub gpu: Option<&'static str>,
    /// The project's `VICTORY_*` lines, so an entry whose switch is set already is left out.
    pub switches: String,
    /// The Agility SDK package version beside the program (diagnose::agility_in_use).
    pub agility: Option<String>,
}

/// One game process: the counts its own output gave.
#[derive(Clone, Debug, Default)]
struct Process {
    made: Option<u64>,
    loaded: Option<u64>,
    refused_lines: u64,
    refused_summary: u64,
    guard_lines: u64,
    guard_most: u64,
    device_removed: bool,
}

/// What the Agility line said.
#[derive(Clone, Debug, PartialEq)]
enum Printed {
    Unknown,
    Version(String),
    WindowsOwn,
}

/// Reads one session's output (every process of one Play) and keeps the counts.
pub(crate) struct Observer {
    context: Context,
    manifest: Option<crate::fix::known_problems::Manifest>,
    processes: Vec<Process>,
    /// Whether any line came from the VIctory renderer (`victory_gpu::`).
    renderer: bool,
    rejected: u64,
    first_frame: Option<f64>,
    first_reading: Option<f64>,
    agility: Printed,
    kept: Vec<String>,
    kept_ids: BTreeSet<String>,
    guard_kept: bool,
    shader_prep: Option<f64>,
    fixes: Vec<String>,
    switches: u32,
    /// When the first game process started: [`Observer::observe`]'s clock.
    started: Option<std::time::Instant>,
}

impl Observer {
    pub(crate) fn new(context: Context) -> Self {
        Self {
            context,
            manifest: crate::fix::known_problems::shipped().ok(),
            processes: Vec::new(),
            renderer: false,
            rejected: 0,
            first_frame: None,
            first_reading: None,
            agility: Printed::Unknown,
            kept: Vec::new(),
            kept_ids: BTreeSet::new(),
            guard_kept: false,
            shader_prep: None,
            fixes: Vec::new(),
            switches: 0,
            started: None,
        }
    }

    /// The Agility SDK version beside the program, once the fixes before Play ran.
    pub(crate) fn agility(&mut self, version: Option<String>) {
        self.context.agility = version;
    }

    /// A game process started with `switches` `VICTORY_`/`KLBF_` switches set by the launcher.
    pub(crate) fn spawned(&mut self, switches: u32) {
        self.started.get_or_insert_with(std::time::Instant::now);
        if self.processes.len() < PROCESSES {
            self.processes.push(Process::default());
        }
        self.switches = self.switches.max(switches);
    }

    /// Seconds the launcher spent preparing shaders before Play (`victory shaders`/`warm`);
    /// 0 says the build was prepared and nothing needed doing.
    pub(crate) fn add_shader_prep(&mut self, seconds: f64) {
        if seconds.is_finite() && seconds >= 0.0 {
            *self.shader_prep.get_or_insert(0.0) += seconds;
        }
    }

    /// The diagnose fixes (`diagnose::FIX_*`) applied and checked before this Play.
    pub(crate) fn fixes(&mut self, ids: &[&str]) {
        for id in ids {
            if !self.fixes.iter().any(|have| have == id) && self.fixes.len() < IDS {
                self.fixes.push(id.chars().take(ID_CHARS).collect());
            }
        }
    }

    fn process(&mut self) -> &mut Process {
        if self.processes.is_empty() {
            self.processes.push(Process::default());
        }
        let last = self.processes.len() - 1;
        &mut self.processes[last]
    }

    /// One line of the game's output, now.
    pub(crate) fn observe(&mut self, line: &str) {
        let seconds = self.started.map_or(0.0, |at| at.elapsed().as_secs_f64());
        self.line(line, seconds);
    }

    /// One line of the game's output, `seconds` after the first process started.
    pub(crate) fn line(&mut self, raw: &str, seconds: f64) {
        let line = strip_ansi(head(raw));
        let line = line.as_ref();
        let seconds = if seconds.is_finite() && seconds >= 0.0 {
            seconds
        } else {
            0.0
        };
        if line.contains("victory_gpu::") {
            self.renderer = true;
        }
        self.known_problems(line);
        // The readings themselves are play_stats.rs's (fps and dips); only the first one's time.
        if renderer_fps(line).is_some() {
            self.first_reading.get_or_insert(seconds);
            return;
        }
        if line.contains("first frame presented") && self.first_frame.is_none() {
            // Only the first process: a restart's first frame is not the session's.
            if self.processes.len() <= 1 {
                self.first_frame = field(line, "ms").map(|ms| ms as f64 / MS_PER_SEC);
            }
            return;
        }
        if line.contains("host pipeline library saved") {
            let (made, loaded) = (field(line, "made"), field(line, "loaded"));
            let process = self.process();
            process.made = made.or(process.made);
            process.loaded = loaded.or(process.loaded);
            return;
        }
        if line.contains("pipeline library rejected") || line.contains("pipelines.rejected") {
            self.rejected += 1;
            return;
        }
        if line.contains("memory guard: a compile is put off") {
            let so_far = field(line, "so_far");
            let process = self.process();
            process.guard_lines += 1;
            process.guard_most = process.guard_most.max(so_far.unwrap_or(0));
            return;
        }
        if line.contains("host pipeline failed") && has_out_of_memory(line) {
            self.process().refused_lines += 1;
            return;
        }
        if let Some(count) = refused_in_summary(line) {
            let process = self.process();
            process.refused_summary = process.refused_summary.max(count);
            return;
        }
        if device_removed(line) {
            self.process().device_removed = true;
            return;
        }
        if let Some(printed) = agility_line(line) {
            self.agility = printed;
        }
    }

    /// Keeps a line when it names a known problem not named yet, and the first memory-guard
    /// line (diagnose reads it together with a refusal), so [`Observer::finish`] can run the
    /// same matching over the whole session in a few lines.
    fn known_problems(&mut self, line: &str) {
        if self.kept.len() >= KEPT_LINES {
            return;
        }
        let one = [line];
        let mut fresh = diagnose::from_log_ids(&one)
            .into_iter()
            .any(|(id, _)| !self.kept_ids.contains(id));
        if !fresh {
            if let Some(manifest) = &self.manifest {
                let owned = [line.to_string()];
                fresh = self
                    .symptoms(manifest, &owned)
                    .iter()
                    .any(|id| !self.kept_ids.contains(id));
            }
        }
        let guard = !self.guard_kept && line.contains("memory guard: a compile is put off");
        if fresh || guard {
            self.guard_kept |= guard;
            for (id, _) in diagnose::from_log_ids(&one) {
                self.kept_ids.insert(id.to_string());
            }
            if let Some(manifest) = &self.manifest {
                let owned = [line.to_string()];
                for id in self.symptoms(manifest, &owned) {
                    self.kept_ids.insert(id);
                }
            }
            self.kept.push(line.to_string());
        }
    }

    /// The lines kept so far that named a known problem, from the whole session.
    pub(crate) fn kept(&self) -> &[String] {
        &self.kept
    }

    /// The manifest entries with a symptom the lines show (an entry without one names no
    /// problem this session had).
    fn symptoms(
        &self,
        manifest: &crate::fix::known_problems::Manifest,
        lines: &[String],
    ) -> Vec<String> {
        crate::fix::known_problems::matching(
            manifest,
            &self.context.slug,
            self.context.gpu,
            lines,
            &self.context.switches,
        )
        .into_iter()
        .filter(|entry| entry.symptom.is_some())
        .map(|entry| entry.id.clone())
        .collect()
    }

    /// The session's `tel` and `diag`. `tel.dips` is left to play_stats.rs, which has the
    /// readings.
    pub(crate) fn finish(&self) -> (Telemetry, Diag) {
        let renderer = self.renderer;
        let count =
            |f: fn(&Process) -> u64| renderer.then(|| small(self.processes.iter().map(f).sum()));
        let saved: Vec<&Process> = self
            .processes
            .iter()
            .filter(|p| p.made.is_some() || p.loaded.is_some())
            .collect();
        let sum = |field: fn(&Process) -> Option<u64>| {
            (!saved.is_empty()).then(|| small(saved.iter().filter_map(|p| field(p)).sum()))
        };
        let tel = Telemetry {
            rv: None,
            ttff: self.first_frame.or(self.first_reading).map(tenth),
            shp: self.shader_prep.map(tenth),
            pmade: sum(|p| p.made),
            ploaded: sum(|p| p.loaded),
            prej: renderer.then_some(small(self.rejected)),
            prefused: count(|p| p.refused_lines.max(p.refused_summary)),
            mguard: count(|p| p.guard_most.max(p.guard_lines)),
            devrm: count(|p| u64::from(p.device_removed)),
            dips: None,
        };
        let mut known: BTreeSet<String> = diagnose::from_log_ids(&self.kept)
            .into_iter()
            .map(|(id, _)| id.to_string())
            .collect();
        if let Some(manifest) = &self.manifest {
            known.extend(self.symptoms(manifest, &self.kept));
        }
        let agi = match &self.agility {
            Printed::Version(version) => Some(version.clone()),
            Printed::WindowsOwn => None,
            Printed::Unknown => self.context.agility.clone().filter(|v| plain_version(v)),
        };
        let diag = Diag {
            kp: Some(
                known
                    .into_iter()
                    .filter(|id| id.chars().count() <= ID_CHARS)
                    .take(IDS)
                    .collect(),
            ),
            fix: Some(self.fixes.clone()),
            agi,
            sw: (!self.processes.is_empty()).then_some(self.switches),
        };
        (tel, diag)
    }

    /// One line for the job log: the parser's version and the counts, nothing else.
    pub(crate) fn summary(tel: &Telemetry, diag: &Diag) -> String {
        let count_text =
            |count: Option<u32>| count.map_or("-".to_string(), |count| count.to_string());
        let seconds_text = |seconds: Option<f64>| {
            seconds.map_or("-".to_string(), |seconds| format!("{seconds:.1}"))
        };
        format!(
            "Build telemetry (parser {PARSER}): first frame {} s, shader preparation {} s, pipelines made {} loaded {}, library rejected {}, refused for memory {}, memory guard {}, device lost {}, dips {}; known problems {}; fixes {}; Agility {}; switches {}",
            seconds_text(tel.ttff),
            seconds_text(tel.shp),
            count_text(tel.pmade),
            count_text(tel.ploaded),
            count_text(tel.prej),
            count_text(tel.prefused),
            count_text(tel.mguard),
            count_text(tel.devrm),
            count_text(tel.dips),
            diag.kp.as_ref().filter(|v| !v.is_empty()).map_or("none".into(), |v| v.join(", ")),
            diag.fix.as_ref().filter(|v| !v.is_empty()).map_or("none".into(), |v| v.join(", ")),
            diag.agi.as_deref().unwrap_or("-"),
            count_text(diag.sw),
        )
    }
}

/// A count as bench-v2 stores it.
fn small(value: u64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

/// The count of `VICTORY_`/`KLBF_` switches among a command's environment.
pub(crate) fn switch_count<'a>(names: impl Iterator<Item = &'a std::ffi::OsStr>) -> u32 {
    names
        .filter_map(|name| name.to_str())
        .filter(|name| name.starts_with("VICTORY_") || name.starts_with("KLBF_"))
        .count() as u32
}

fn tenth(value: f64) -> f64 {
    (value * TENTHS).round() / TENTHS
}

/// The first [`LINE_BYTES`] of a line, cut at a character.
fn head(line: &str) -> &str {
    if line.len() <= LINE_BYTES {
        return line;
    }
    let mut end = LINE_BYTES;
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    &line[..end]
}

/// The line without terminal escape sequences (`ESC [ … final`, or `ESC` and one character).
pub(crate) fn strip_ansi(line: &str) -> Cow<'_, str> {
    if !line.contains('\x1b') {
        return Cow::Borrowed(line);
    }
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();
    while let Some(next) = chars.next() {
        if next != '\x1b' {
            out.push(next);
            continue;
        }
        match chars.next() {
            Some('[') => {
                for character in chars.by_ref() {
                    if ('\x40'..='\x7e').contains(&character) {
                        break;
                    }
                }
            }
            Some(']') => {
                // An operating-system command runs to BEL or ESC \.
                for character in chars.by_ref() {
                    if character == '\x07' || character == '\x1b' {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
    Cow::Owned(out)
}

/// A tracing field's whole-number value: ` name=123`.
fn field(line: &str, name: &str) -> Option<u64> {
    let key = format!(" {name}=");
    let at = line.find(&key)? + key.len();
    let digits: String = line[at..]
        .chars()
        .take_while(char::is_ascii_digit)
        .take(U64_MAX_DIGITS)
        .collect();
    digits.parse().ok()
}

fn has_out_of_memory(line: &str) -> bool {
    line.contains("0x8007000e") || line.contains("0x8007000E")
}

/// The pipelines refused for memory in a `pipeline failures: N host pipelines failed (…)`
/// summary: the sum of its `N <stage> 0x8007000e` reasons.
fn refused_in_summary(line: &str) -> Option<u64> {
    let (_, rest) = line.split_once("pipeline failures: ")?;
    let (_, reasons) = rest.split_once("host pipelines failed (")?;
    let reasons = reasons
        .split_once(')')
        .map_or(reasons, |(inside, _)| inside);
    Some(
        reasons
            .split("; ")
            .filter(|reason| has_out_of_memory(reason))
            .filter_map(|reason| reason.split_whitespace().next()?.parse::<u64>().ok())
            .sum(),
    )
}

fn device_removed(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    diagnose::DEVICE_REMOVED_TOKENS
        .iter()
        .chain(&["DXGI_ERROR_DEVICE_HUNG", "0x887A0006"])
        .any(|token| lower.contains(&token.to_ascii_lowercase()))
}

/// What a VIctory-NVIDIA Agility line says, without its path.
fn agility_line(line: &str) -> Option<Printed> {
    if let Some((_, rest)) = line.split_once(" is the D3D12 Agility SDK ") {
        let version: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit() || *c == '.')
            .take(AGILITY_VERSION_MAX)
            .collect();
        let version = version.trim_end_matches('.').to_string();
        return plain_version(&version).then_some(Printed::Version(version));
    }
    line.contains("is not a D3D12 Agility SDK runtime Windows can use")
        .then_some(Printed::WindowsOwn)
}

/// `1.618` or `1.620.2`: digits and dots only, short.
fn plain_version(text: &str) -> bool {
    (AGILITY_VERSION_MIN..=AGILITY_VERSION_MAX).contains(&text.len())
        && text.contains('.')
        && text.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= VERSION_PART_MAX_DIGITS
                && part.bytes().all(|b| b.is_ascii_digit())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Lines from the logs in issues #66 and #101 and diagnose.rs's fixtures, with the
    /// player's folders and the per-frame summaries' long tails cut.
    const ISSUE_101: &str = include_str!("../../fixtures/telemetry/issue-101-device-removed.txt");
    const ISSUE_66: &str =
        include_str!("../../fixtures/telemetry/issue-66-unhandled-exception.txt");
    const NVIDIA_COMMIT: &str = include_str!("../../fixtures/telemetry/nvidia-commit-memory.txt");

    fn context() -> Context {
        Context {
            slug: "trustno1-coder_VIctory-NVIDIA".into(),
            gpu: Some("nvidia"),
            switches: String::new(),
            agility: Some("1.620.2".into()),
        }
    }

    /// Feeds `log`, one line a second (readings every 5 s in the fixtures).
    fn run(log: &str) -> Observer {
        let mut observer = Observer::new(context());
        observer.spawned(3);
        for (i, line) in log.lines().enumerate() {
            observer.line(line, i as f64);
        }
        observer
    }

    #[test]
    fn colour_codes_are_stripped_whole() {
        let line = "\x1b[2m2026-11-28T23:50:41.198956Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 243.7 fps, 4.1 ms/frame";
        assert_eq!(
            strip_ansi(line),
            "2026-11-28T23:50:41.198956Z  INFO victory_gpu::host: 243.7 fps, 4.1 ms/frame"
        );
        assert_eq!(strip_ansi("plain"), Cow::Borrowed("plain"));
        assert_eq!(strip_ansi("cut \x1b["), "cut ");
        assert_eq!(strip_ansi("\x1b]0;title\x07after"), "after");
    }

    #[test]
    fn a_device_lost_after_eight_minutes_counts_once_and_names_its_problem() {
        let (tel, diag) = run(ISSUE_101).finish();
        assert_eq!(tel.devrm, Some(1), "several lines, one loss");
        assert_eq!(tel.prefused, Some(0));
        assert_eq!(tel.mguard, Some(0));
        assert_eq!(tel.prej, Some(0));
        assert_eq!(tel.pmade, None, "the crash saved no library");
        assert_eq!(tel.rv, None);
        assert_eq!(tel.ttff, None, "the tail has no reading");
        assert_eq!(
            diag.kp,
            Some(vec![diagnose::LOG_DEVICE_REMOVED.to_string()])
        );
        assert_eq!(diag.sw, Some(3));
    }

    #[test]
    fn an_unhandled_exception_with_ansi_codes_is_read() {
        let (tel, diag) = run(ISSUE_66).finish();
        assert_eq!(
            diag.kp,
            Some(vec![diagnose::LOG_UNHANDLED_EXCEPTION.to_string()])
        );
        assert_eq!(tel.devrm, Some(0));
        // One reading, at the line it came on: the fallback when no first-frame line exists.
        let at = ISSUE_66
            .lines()
            .position(|line| line.contains(" fps, "))
            .unwrap();
        assert_eq!(tel.ttff, Some(at as f64));
    }

    #[test]
    fn the_commit_running_out_gives_refusals_guard_counts_and_the_library() {
        let observer = run(NVIDIA_COMMIT);
        let (tel, diag) = observer.finish();
        let known = diag.kp.clone().unwrap();
        assert_eq!(tel.ttff, Some(41.2), "first frame presented ms=41234");
        assert_eq!(tel.pmade, Some(413));
        assert_eq!(tel.ploaded, Some(407));
        assert_eq!(
            tel.mguard,
            Some(1024),
            "the largest so_far, not the line count"
        );
        assert_eq!(tel.prefused, Some(1137), "the summary's 0x8007000e reasons");
        assert_eq!(tel.prej, Some(1));
        assert_eq!(
            diag.agi.as_deref(),
            Some("1.618"),
            "the printed version wins"
        );
        assert!(
            known.contains(&diagnose::LOG_COMMIT_MEMORY.to_string()),
            "{known:?}"
        );
        assert!(!known.contains(&diagnose::LOG_OUT_OF_MEMORY.to_string()));
        assert!(observer.kept.len() <= 4, "{:?}", observer.kept);
        // No path, name or hash from the lines is in the result.
        let json = serde_json::to_string(&(tel, diag)).unwrap();
        for leak in ["Users", "D3D12Core", "37e19ccb", "\\"] {
            assert!(!json.contains(leak), "{json}");
        }
    }

    #[test]
    fn a_renderer_whose_counters_are_not_known_counts_nothing() {
        let mut observer = Observer::new(context());
        observer.line("INFO larp_gpu::host: 57.1 fps, 17.5 ms/frame", 9.0);
        let (tel, _) = observer.finish();
        assert_eq!(tel.ttff, Some(9.0));
        assert_eq!((tel.devrm, tel.prej, tel.mguard), (None, None, None));
    }

    #[test]
    fn the_first_reading_times_ttff_without_a_first_frame_line() {
        let mut observer = Observer::new(Context::default());
        observer.line(
            "\x1b[2mvictory_gpu::host\x1b[0m: 12.0 fps, 80.0 ms/frame",
            37.25,
        );
        observer.line("victory_gpu::host: 40.0 fps, 25.0 ms/frame", 42.0);
        let (tel, _) = observer.finish();
        assert_eq!(tel.ttff, Some(37.3));
        assert_eq!(tel.devrm, Some(0));
        assert_eq!(tel.dips, None, "play_stats.rs fills it");
    }

    #[test]
    fn a_build_without_renderer_output_measures_nothing() {
        let mut observer = Observer::new(Context {
            agility: Some("1.620.2".into()),
            ..Context::default()
        });
        observer.line("Compiling the world", 1.0);
        observer.fixes(&[diagnose::FIX_AGILITY, diagnose::FIX_AGILITY]);
        observer.add_shader_prep(80.0);
        observer.add_shader_prep(3.26);
        observer.add_shader_prep(f64::NAN);
        let (tel, diag) = observer.finish();
        assert_eq!(
            tel,
            Telemetry {
                shp: Some(83.3),
                ..Telemetry::default()
            }
        );
        assert_eq!(diag.fix, Some(vec![diagnose::FIX_AGILITY.to_string()]));
        assert_eq!(diag.agi.as_deref(), Some("1.620.2"), "the launcher's check");
        assert_eq!(diag.kp, Some(Vec::new()));
        assert_eq!(diag.sw, None, "no game process started");
        assert!(Observer::summary(&tel, &diag).starts_with("Build telemetry (parser 1)"));
    }

    #[test]
    fn windows_own_runtime_means_no_agility_and_versions_stay_plain() {
        let mut observer = Observer::new(context());
        observer.line(r"C:\Games\VI\D3D12\D3D12Core.dll is not a D3D12 Agility SDK runtime Windows can use: Windows' own is used.", 0.0);
        assert_eq!(observer.finish().1.agi, None);
        assert_eq!(agility_line("x is the D3D12 Agility SDK 1.: asking"), None);
        assert!(!plain_version("1.620.2-rc"));
        assert!(plain_version("1.620.2"));
    }

    #[test]
    fn restarts_add_up_per_process_and_memory_stays_bounded() {
        let mut observer = Observer::new(context());
        for run in 0..3 {
            observer.spawned(run);
            observer.line("INFO victory_gpu::pipeline::library: host pipeline library saved bytes=1 made=10 loaded=5", 1.0);
            observer.line(
                "ERROR victory_gpu::host: host GPU device removed (0x887A0005)",
                2.0,
            );
            observer.line("VIctory: host GPU failure: device removed", 2.0);
        }
        let (tel, diag) = observer.finish();
        assert_eq!(
            (tel.pmade, tel.ploaded, tel.devrm),
            (Some(30), Some(15), Some(3))
        );
        assert_eq!(diag.sw, Some(2));
        for i in 0..2_000 {
            observer.line(
                &format!("VIctory: unhandled exception 0x{i:08x} at x+0x1"),
                3.0,
            );
            observer.line(&"é".repeat(LINE_BYTES), 3.0);
        }
        assert!(observer.kept.len() <= KEPT_LINES);
    }

    #[test]
    fn garbage_never_panics() {
        let mut observer = Observer::new(context());
        for line in [
            "",
            "\x1b",
            "\x1b[",
            "victory_gpu::host:  fps, ms/frame",
            "victory_gpu::host: inf fps, 1 ms/frame",
            "pipeline failures: x host pipelines failed (",
            "pipeline failures: 3 host pipelines failed (99999999999999999999999 compute 0x8007000e)",
            "host pipeline library saved made=",
            "memory guard: a compile is put off so_far=18446744073709551616",
            "first frame presented ms=-1",
        ] {
            observer.line(line, f64::NAN);
        }
        let (tel, _) = observer.finish();
        assert_eq!(tel.prefused, Some(0));
    }

    #[test]
    fn switches_are_counted_by_their_prefix() {
        let names = ["VICTORY_SCALE", "KLBF_PRESET", "PATH", "victory_lower"];
        assert_eq!(
            switch_count(names.iter().map(|n| std::ffi::OsStr::new(*n))),
            2
        );
    }
}
