// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

use crate::bench::session_record::{FpsStats, SessionRecord};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, VecDeque};
use std::sync::{Arc, Mutex};
use std::time::Instant;

/// Milliseconds in a second.
const MS_PER_SEC: u64 = 1000;
/// Seconds in a minute.
const SECS_PER_MINUTE: u64 = 60;
/// Seconds in an hour.
const SECS_PER_HOUR: u64 = 3600;
/// A reading of exactly this many fps (a capped frame rate) can be left out of the averages.
const CAPPED_FPS: f64 = 60.0;
/// Percent: a whole.
const PERCENT: u32 = 100;
/// The reading interval is rounded to a hundredth of a second: this many parts to one.
const HUNDREDTHS: f64 = 100.0;
/// Frame rates are rounded to a tenth: this many parts to one.
const TENTHS: f64 = 10.0;
/// A dip is a reading under this share of the median.
const DIP_SHARE: f64 = 0.5;
/// The share of readings the 5% low is under.
const FIVE_PERCENT: f64 = 0.05;
/// The share of readings the 1% low is under.
const ONE_PERCENT: f64 = 0.01;

type Records = BTreeMap<String, Record>;

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(from = "Records", into = "Records")]
pub struct History(Arc<Mutex<Records>>);

#[derive(Clone, Default, Serialize, Deserialize)]
struct Record {
    total_ms: u64,
    session_ms: u64,
    samples: u64,
    mean_fps: f64,
    latest_fps: Option<f64>,
    #[serde(default)]
    all_sessions: Option<FpsAverage>,
    #[serde(default)]
    without_exact_60: FpsAverage,
    #[serde(skip)]
    started: Option<Instant>,
    /// This session's readings: seconds since it started, and the frame rate.
    #[serde(skip)]
    readings: Vec<(f64, f64)>,
    /// The last sessions, measured (session_record.rs), newest last.
    #[serde(default, skip_serializing_if = "VecDeque::is_empty")]
    sessions: VecDeque<SessionRecord>,
}

impl Record {
    fn average(&self) -> FpsAverage {
        // Older versions saved only the most recent session and its sample count.
        self.all_sessions.unwrap_or(FpsAverage {
            samples: self.samples,
            mean: self.mean_fps,
        })
    }

    fn snapshot(&self, now: Instant) -> Self {
        let mut record = self.clone();
        if let Some(started) = record.started.take() {
            let ms = now.saturating_duration_since(started).as_millis() as u64;
            record.total_ms = record.total_ms.saturating_add(ms);
            // One Play is one session across the F1 menu's restarts: its starts add up.
            record.session_ms = record.session_ms.saturating_add(ms);
        }
        record
    }

    fn selected_average(&self, include_exact_60: bool) -> Option<f64> {
        let avg = if include_exact_60 {
            self.average()
        } else {
            self.without_exact_60
        };
        (avg.samples > 0).then_some(avg.mean)
    }
}

#[derive(Clone, Copy, Default, Serialize, Deserialize)]
struct FpsAverage {
    samples: u64,
    mean: f64,
}

impl FpsAverage {
    fn observe(&mut self, value: f64) {
        self.samples += 1;
        self.mean += (value - self.mean) / self.samples as f64;
    }
}

pub struct ProfileStats {
    pub playtime: String,
    pub average_fps: Option<f64>,
    #[cfg(test)]
    pub latest_fps: Option<f64>,
    #[cfg(test)]
    pub playing: bool,
}

impl From<Records> for History {
    fn from(records: Records) -> Self {
        Self(Arc::new(Mutex::new(records)))
    }
}

impl From<History> for Records {
    fn from(history: History) -> Self {
        let records = history.0.lock().unwrap();
        let now = Instant::now();
        records
            .iter()
            .map(|(key, record)| (key.clone(), record.snapshot(now)))
            .collect()
    }
}

impl History {
    pub fn start(&self, key: String) -> Session {
        let mut records = self.0.lock().unwrap();
        let record = records.entry(key.clone()).or_default();
        *record = Record {
            total_ms: record.total_ms,
            all_sessions: Some(record.average()),
            without_exact_60: record.without_exact_60,
            started: Some(Instant::now()),
            sessions: std::mem::take(&mut record.sessions),
            ..Record::default()
        };
        Session {
            history: self.clone(),
            key,
            at: std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            starts: 1,
            exit: None,
            ended_by_launcher: false,
            peak: crate::platform::ProcessPeak::default(),
            tel: None,
            diag: None,
        }
    }

    /// The measured sessions of a project, newest last (at most `crate::bench::session_record::KEPT`).
    pub fn sessions(&self, key: &str) -> Vec<SessionRecord> {
        self.0
            .lock()
            .unwrap()
            .get(key)
            .map(|record| record.sessions.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[cfg(test)]
    pub fn averages(&self, include_exact_60: bool) -> BTreeMap<String, f64> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .filter_map(|(key, record)| {
                record
                    .selected_average(include_exact_60)
                    .map(|fps| (key.clone(), fps))
            })
            .collect()
    }

    pub fn reset_fps(&self, key: &str) {
        if let Some(record) = self.0.lock().unwrap().get_mut(key) {
            record.all_sessions = Some(FpsAverage::default());
            record.without_exact_60 = FpsAverage::default();
        }
    }

    pub fn profile(&self, key: &str, include_exact_60: bool) -> Option<ProfileStats> {
        let records = self.0.lock().unwrap();
        let record = records.get(key)?;
        Some(ProfileStats {
            playtime: duration(record.snapshot(Instant::now()).total_ms),
            average_fps: record.selected_average(include_exact_60),
            #[cfg(test)]
            latest_fps: record.latest_fps,
            #[cfg(test)]
            playing: record.started.is_some(),
        })
    }
}

fn duration(ms: u64) -> String {
    let seconds = ms / MS_PER_SEC;
    match seconds {
        0 => "<1s".into(),
        1..SECS_PER_MINUTE => format!("{seconds}s"),
        SECS_PER_MINUTE..SECS_PER_HOUR => format!("{}m", seconds / SECS_PER_MINUTE),
        _ => format!(
            "{}h {}m",
            seconds / SECS_PER_HOUR,
            seconds / SECS_PER_MINUTE % SECS_PER_MINUTE
        ),
    }
}

/// One Play: every start of the game in it (the F1 menu restarts it), until it is finished.
pub struct Session {
    history: History,
    key: String,
    /// When it started, in seconds since 1970.
    at: u64,
    starts: u32,
    /// How the last start ended.
    exit: Option<std::process::ExitStatus>,
    /// The launcher ended the last start (the F1 menu's restart), not the game or the player.
    ended_by_launcher: bool,
    /// The most memory the game used over every start.
    peak: crate::platform::ProcessPeak,
    /// The build's own telemetry and diagnostics, filled from its lines while it runs
    /// (telemetry.rs); `None` until something is known. `tel.dips` is set at the end.
    pub tel: Option<crate::bench::session_record::Telemetry>,
    pub diag: Option<crate::bench::session_record::Diag>,
}

/// A session as far as it got: when it started (seconds since 1970) and its frame rate so far.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct SoFar {
    pub at: u64,
    pub fps: Option<FpsStats>,
}

/// What the Play's end adds to its record: everything not measured from the game's output.
pub struct Finish {
    pub stopped_by_player: bool,
    pub through_runner: bool,
    /// The record with the PC, the build and the launch configuration filled in.
    pub record: SessionRecord,
}

impl Session {
    /// The session now, while the game runs.
    pub fn so_far(&self) -> SoFar {
        let records = self.history.0.lock().unwrap();
        let readings = records.get(&self.key).map(|record| &record.readings);
        SoFar {
            at: self.at,
            fps: readings
                .and_then(|readings| fps_report(readings))
                .map(|report| report.stats),
        }
    }

    /// The game started again within this Play (after the F1 menu's restart).
    pub fn restarted(&mut self) {
        self.starts += 1;
        let mut records = self.history.0.lock().unwrap();
        if let Some(record) = records.get_mut(&self.key) {
            record.started.get_or_insert_with(Instant::now);
        }
    }

    /// One start of the game ended: `exit` is its status (None when it could not be read),
    /// `by_launcher` whether the launcher closed it, `peak` the memory it used at most.
    pub fn process_ended(
        &mut self,
        exit: Option<std::process::ExitStatus>,
        by_launcher: bool,
        peak: crate::platform::ProcessPeak,
    ) {
        self.stop_clock();
        self.exit = exit;
        self.ended_by_launcher = by_launcher;
        self.peak.merge(peak);
    }

    /// Ends the Play: keeps its record with the project's last ones, and returns it.
    pub fn finish(self, finish: Finish) -> SessionRecord {
        self.stop_clock();
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        let exit = self
            .exit
            .as_ref()
            .map(crate::bench::session_record::ProcessExit::of);
        let report = fps_report(&record.readings);
        let mut out = SessionRecord {
            at: self.at,
            len: record.session_ms / MS_PER_SEC,
            exit: crate::bench::session_record::classify(
                exit,
                finish.stopped_by_player,
                self.ended_by_launcher,
                finish.through_runner,
            ),
            code: exit.and_then(|e| e.code),
            signal: exit.and_then(|e| e.signal),
            starts: self.starts,
            ..finish.record
        };
        if self.tel.is_some() {
            out.tel = self.tel.clone();
        }
        if self.diag.is_some() {
            out.diag = self.diag.clone();
        }
        // A runner's process is not the game's: its memory says nothing.
        if !finish.through_runner {
            let vram = self.peak.vram_bytes.map(crate::bench::session_record::gb);
            out.mem = crate::bench::session_record::MemPeak {
                ram: self.peak.ram_bytes.map(crate::bench::session_record::gb),
                vram,
                vlim: crate::bench::session_record::vram_limit(vram, out.vram.map(f64::from)),
            };
        }
        if let Some(report) = &report {
            out.tel.get_or_insert_with(Default::default).dips = Some(report.dips);
        }
        out.fps = report.map(|report| report.stats);
        out.tidy();
        record.sessions.push_back(out.clone());
        while record.sessions.len() > crate::bench::session_record::KEPT {
            record.sessions.pop_front();
        }
        // Dropping the session stops its clock, which takes the lock again.
        drop(records);
        out
    }

    pub fn observe(&self, line: &str) {
        if let Some(value) = renderer_fps(line) {
            let mut records = self.history.0.lock().unwrap();
            let record = records.get_mut(&self.key).unwrap();
            let mut avg = record.average();
            avg.observe(value);
            record.all_sessions = Some(avg);
            if value != CAPPED_FPS {
                record.without_exact_60.observe(value);
            }
            record.samples += 1;
            record.mean_fps += (value - record.mean_fps) / record.samples as f64;
            record.latest_fps = Some(value);
            // Timed in play time, summed over the starts: so the warm-up is the first 2 min played,
            // and no reading is later than the session's length.
            let at = record.session_ms as f64 / MS_PER_SEC as f64
                + record.started.map_or(0.0, |s| s.elapsed().as_secs_f64());
            record.readings.push((at, value));
        }
    }

    pub fn stop_clock(&self) {
        let mut records = self.history.0.lock().unwrap();
        let record = records.get_mut(&self.key).unwrap();
        *record = record.snapshot(Instant::now());
    }

    pub fn summary(&self) -> String {
        let records = self.history.0.lock().unwrap();
        let record = &records[&self.key];
        let fps = if record.samples == 0 {
            "FPS unavailable (no renderer readings)".into()
        } else {
            format!(
                "{:.1} FPS average across {} renderer readings",
                record.mean_fps, record.samples
            )
        };
        let mut summary = format!("Session playtime {} · {fps}", duration(record.session_ms));
        if let Some(report) = session_report(&record.readings) {
            summary.push('\n');
            summary.push_str(&report);
        }
        summary
    }
}

/// The readings taken while the first shaders compile, left out of the report (as KLBF Lab's
/// shared measurement method leaves out the start).
const WARM_UP_SECONDS: f64 = 120.0;

/// The frame-rate bands of the report, highest first: (lowest fps in the band, its name).
const BANDS: &[(f64, &str)] = &[
    (60.0, "60+"),
    (30.0, "30-60"),
    (20.0, "20-30"),
    (10.0, "10-20"),
    (5.0, "5-10"),
    (0.0, "under 5 (freezes)"),
];

/// A session's frame rate, measured (see [`session_report`]), with what its text needs.
struct FpsReport {
    stats: FpsStats,
    /// Readings in each band of `BANDS`.
    counts: Vec<usize>,
    whole_session: bool,
    /// Unrounded, for the text.
    average: f64,
    median: f64,
    p5: f64,
    p1: f64,
    /// Readings under half the median.
    dips: u32,
}

/// Shares in percent that sum to exactly 100 (largest remainder), for counts summing to `total`.
fn percentages(counts: &[usize], total: usize) -> Vec<u32> {
    if total == 0 {
        return vec![0; counts.len()];
    }
    let exact: Vec<f64> = counts
        .iter()
        .map(|count| *count as f64 * f64::from(PERCENT) / total as f64)
        .collect();
    let mut shares: Vec<u32> = exact.iter().map(|share| share.floor() as u32).collect();
    let left = PERCENT.saturating_sub(shares.iter().sum::<u32>());
    let mut order: Vec<usize> = (0..counts.len()).collect();
    order.sort_by(|left, right| {
        (exact[*right] - exact[*right].floor())
            .total_cmp(&(exact[*left] - exact[*left].floor()))
            .then(left.cmp(right))
    });
    for i in order.into_iter().take(left as usize) {
        shares[i] += 1;
    }
    shares
}

/// The median of sorted, non-empty `values`.
fn median_of(values: &[f64]) -> f64 {
    let count = values.len();
    if count % 2 == 1 {
        values[count / 2]
    } else {
        (values[count / 2 - 1] + values[count / 2]) / 2.0
    }
}

fn one_decimal(value: f64) -> f64 {
    (value * TENTHS).round() / TENTHS
}

/// The frame rate of a session's readings (seconds since its start, fps): the readings after the
/// warm-up when later ones exist, else all of them. `None` without readings.
fn fps_report(readings: &[(f64, f64)]) -> Option<FpsReport> {
    let after: Vec<(f64, f64)> = readings
        .iter()
        .copied()
        .filter(|(at, _)| *at >= WARM_UP_SECONDS)
        .collect();
    let whole_session = after.is_empty();
    let used = if whole_session {
        readings.to_vec()
    } else {
        after
    };
    if used.is_empty() {
        return None;
    }
    let mut values: Vec<f64> = used.iter().map(|(_, fps)| *fps).collect();
    values.sort_by(f64::total_cmp);
    let count = values.len();
    // The value under which that share of the readings falls (nearest rank).
    let low = |share: f64| values[((count as f64 * share).ceil() as usize).clamp(1, count) - 1];
    let median = median_of(&values);
    let average = values.iter().sum::<f64>() / count as f64;
    let mut counts = Vec::new();
    let mut above = f64::INFINITY;
    for (floor, _) in BANDS {
        counts.push(
            values
                .iter()
                .filter(|fps| **fps >= *floor && **fps < above)
                .count(),
        );
        above = *floor;
    }
    // The renderer's reading interval, as measured: the median gap between readings.
    let mut times: Vec<f64> = used.iter().map(|(at, _)| *at).collect();
    times.sort_by(f64::total_cmp);
    let mut gaps: Vec<f64> = times
        .windows(2)
        .map(|w| w[1] - w[0])
        .filter(|gap| *gap > 0.0)
        .collect();
    gaps.sort_by(f64::total_cmp);
    let interval = (!gaps.is_empty()).then(|| (median_of(&gaps) * HUNDREDTHS).round() / HUNDREDTHS);
    let dips = values
        .iter()
        .filter(|fps| **fps < median * DIP_SHARE)
        .count() as u32;
    let (five_percent_low, one_percent_low) = (low(FIVE_PERCENT), low(ONE_PERCENT));
    Some(FpsReport {
        stats: FpsStats {
            n: count as u32,
            t0: times[0].max(0.0) as u64,
            t1: times[count - 1].max(0.0) as u64,
            avg: one_decimal(average),
            med: one_decimal(median),
            p5: one_decimal(five_percent_low),
            p1: one_decimal(one_percent_low),
            bands: percentages(&counts, count),
            iv: interval,
        },
        counts,
        whole_session,
        average,
        median,
        p5: five_percent_low,
        p1: one_percent_low,
        dips,
    })
}

impl FpsReport {
    fn text(&self) -> String {
        let count = self.stats.n as usize;
        let note = if self.whole_session {
            "whole session, shorter than 2 min"
        } else {
            "after the first 2 min"
        };
        let bands: Vec<String> = BANDS
            .iter()
            .zip(&self.counts)
            .filter(|(_, inside)| **inside > 0)
            .map(|((_, name), inside)| {
                format!(
                    "{name} {}%",
                    (inside * PERCENT as usize + count / 2) / count
                )
            })
            .collect();
        format!(
            "Frame rate ({note}, {count} readings): average {:.1}, median {:.1}, 5% low {:.1}, 1% low {:.1} · time in each band: {}",
            self.average,
            self.median,
            self.p5,
            self.p1,
            bands.join(", ")
        )
    }
}

/// A session's frame rate the way KLBF Lab's shared method reports it, so numbers from
/// different builds can be compared: the average, median, 5 % low and 1 % low, and the share
/// of readings in each band. The first two minutes are left out when later readings exist.
/// `None` without readings.
fn session_report(readings: &[(f64, f64)]) -> Option<String> {
    fps_report(readings).map(|report| report.text())
}

impl Drop for Session {
    fn drop(&mut self) {
        self.stop_clock();
    }
}

// Both plain and ANSI-colored tracing prefixes end in whitespace before the FPS value.
/// VIctory's renderer, whose lines give the frame rate; the other runtimes' are in
/// [`crate::runtime::log`].
const VICTORY_RENDERER: &str = "victory_gpu::host";

pub(crate) fn renderer_fps(line: &str) -> Option<f64> {
    let (prefix, rest) = line.split_once(" fps, ")?;
    if !prefix.contains(VICTORY_RENDERER) && !crate::runtime::log::is_frame_rate(prefix) {
        return None;
    }
    let (ms, _) = rest.split_once(" ms/frame")?;
    let ms: f64 = ms.parse().ok()?;
    let fps: f64 = prefix.split_whitespace().next_back()?.parse().ok()?;
    (ms.is_finite() && ms >= 0.0 && fps.is_finite() && fps >= 0.0).then_some(fps)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bench::session_record;
    use std::time::Duration;

    #[test]
    fn checkpoints_include_live_time_once_and_totals_survive_relaunch() {
        let history = History::default();
        let session = history.start("scarlett".into());
        history
            .0
            .lock()
            .unwrap()
            .get_mut("scarlett")
            .unwrap()
            .started = Some(Instant::now() - Duration::from_secs(90));
        session.observe("\x1b[2mvictory_gpu::host\x1b[0m\x1b[2m:\x1b[0m 12.4 fps, 80.5 ms/frame (42.2 preparing)");
        let live = history.profile("scarlett", true).unwrap();
        assert!(live.playing);
        assert_eq!(live.playtime, "1m");
        assert_eq!(live.latest_fps, Some(12.4));
        let checkpoint = serde_json::to_string(&history).unwrap();
        let restored: History = serde_json::from_str(&checkpoint).unwrap();
        assert!(!restored.profile("scarlett", true).unwrap().playing);
        assert!(restored.profile("unplayed", true).is_none());
        session.stop_clock();
        let ms = history.0.lock().unwrap()["scarlett"].total_ms;
        drop(session);
        assert_eq!(history.0.lock().unwrap()["scarlett"].total_ms, ms);
        let next = restored.start("scarlett".into());
        assert_eq!(restored.profile("scarlett", true).unwrap().latest_fps, None);
        drop(next);
        assert_eq!(restored.profile("scarlett", true).unwrap().playtime, "1m");
        assert_eq!(
            restored.profile("scarlett", true).unwrap().average_fps,
            Some(12.4)
        );
    }

    #[test]
    fn older_readings_and_new_sessions_are_sample_weighted_and_reset_independently() {
        let history: History = serde_json::from_str(r#"{"a":{"total_ms":120000,"session_ms":10000,"samples":3,"mean_fps":20.0,"latest_fps":22.0}}"#).unwrap();
        assert_eq!(history.averages(true)["a"], 20.0);
        let second = history.start("b".into());
        second.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        let first = history.start("a".into());
        first.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        assert_eq!(history.averages(true)["a"], 30.0);
        history.reset_fps("a");
        let reloaded: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert!(!reloaded.averages(true).contains_key("a"));
        assert_eq!(reloaded.averages(true)["b"], 50.0);
        assert_eq!(reloaded.profile("a", true).unwrap().playtime, "2m");
        first.observe("victory_gpu::host: 40 fps, 25 ms/frame");
        assert_eq!(history.averages(true)["a"], 40.0);
        assert!(first
            .summary()
            .contains("50.0 FPS average across 2 renderer readings"));
        drop(first);
        drop(history.start("a".into()));
        assert_eq!(history.averages(true)["a"], 40.0);
    }

    #[test]
    fn exact_filter_is_reversible_and_never_guesses_from_legacy_means() {
        let old: History = serde_json::from_str(r#"{"p":{"total_ms":1000,"session_ms":1000,"samples":2,"mean_fps":45.0,"latest_fps":60.0}}"#).unwrap();
        assert_eq!(old.averages(true)["p"], 45.0);
        assert!(old.averages(false).is_empty());
        let session = old.start("p".into());
        session.observe("victory_gpu::host: 60.0 fps, 16.7 ms/frame");
        assert!(old.averages(false).is_empty());
        for sample in [59.9, 60.1, 30.0] {
            session.observe(&format!("victory_gpu::host: {sample} fps, 16.7 ms/frame"));
        }
        assert_eq!(old.profile("p", false).unwrap().average_fps, Some(50.0));
        assert_eq!(old.averages(true)["p"], 50.0);
        drop(session);
        let next = old.start("p".into());
        next.observe("victory_gpu::host: 60 fps, 16.7 ms/frame");
        let restored: History =
            serde_json::from_str(&serde_json::to_string(&old).unwrap()).unwrap();
        assert_eq!(restored.averages(false)["p"], 50.0);
        assert!(restored.averages(true)["p"] > 51.0);
        restored.reset_fps("p");
        assert!(restored.averages(false).is_empty() && restored.averages(true).is_empty());
    }

    #[test]
    fn the_session_report_leaves_out_the_warm_up_and_gives_lows_and_bands() {
        assert_eq!(session_report(&[]), None);
        // Warm-up readings (1 fps) are left out once later ones exist.
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = session_report(&readings).unwrap();
        assert!(
            report.starts_with("Frame rate (after the first 2 min, 100 readings):"),
            "{report}"
        );
        assert!(report.contains("average 39.3, median 40.0"), "{report}");
        assert!(report.contains("5% low 40.0, 1% low 4.0"), "{report}");
        assert!(
            report.contains("30-60 98%, under 5 (freezes) 2%"),
            "{report}"
        );
        // A short session keeps all of its readings, and says so.
        let short = session_report(&[(1.0, 10.0), (6.0, 20.0)]).unwrap();
        assert!(
            short.contains("whole session, shorter than 2 min, 2 readings"),
            "{short}"
        );
        assert!(short.contains("median 15.0"), "{short}");
    }

    #[test]
    fn the_structured_report_matches_the_text_and_measures_the_interval() {
        assert!(fps_report(&[]).is_none());
        let mut readings: Vec<(f64, f64)> = (0..10).map(|i| (i as f64 * 5.0, 1.0)).collect();
        readings.extend((0..100).map(|i| (130.0 + i as f64 * 5.0, if i < 2 { 4.0 } else { 40.0 })));
        let report = fps_report(&readings).unwrap();
        let stats = &report.stats;
        assert_eq!((stats.n, stats.t0, stats.t1), (100, 130, 625));
        assert_eq!(
            (stats.avg, stats.med, stats.p5, stats.p1),
            (39.3, 40.0, 40.0, 4.0)
        );
        assert_eq!(stats.bands, vec![0, 98, 0, 0, 0, 2]);
        assert_eq!(stats.iv, Some(5.0));
        assert_eq!(report.dips, 2);
        assert!(stats.p1 <= stats.p5 && stats.p5 <= stats.med);
        // Short sessions keep every reading; one reading has no interval.
        let one = fps_report(&[(3.0, 25.0)]).unwrap();
        assert_eq!(
            (one.stats.n, one.stats.iv, one.whole_session),
            (1, None, true)
        );
        // Bands always sum to 100, where rounding each would not.
        let thirds: Vec<(f64, f64)> = [70.0, 45.0, 25.0]
            .iter()
            .enumerate()
            .map(|(i, fps)| (i as f64, *fps))
            .collect();
        let bands = fps_report(&thirds).unwrap().stats.bands;
        assert_eq!(bands.iter().sum::<u32>(), 100, "{bands:?}");
        assert_eq!(
            percentages(&[1, 1, 1, 0, 0, 0], 3),
            vec![34, 33, 33, 0, 0, 0]
        );
        assert_eq!(percentages(&[0; 6], 0), vec![0; 6]);
    }

    #[test]
    fn one_play_is_one_session_across_restarts() {
        let history = History::default();
        let mut session = history.start("p".into());
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(200));
        session.observe("victory_gpu::host: 30 fps, 33 ms/frame");
        // The launcher closes it for the F1 menu, and starts it again.
        session.process_ended(
            None,
            true,
            crate::platform::ProcessPeak {
                ram_bytes: Some(3 << 30),
                vram_bytes: Some(11_800 << 20),
            },
        );
        session.restarted();
        history.0.lock().unwrap().get_mut("p").unwrap().started =
            Some(Instant::now() - Duration::from_secs(100));
        session.observe("victory_gpu::host: 50 fps, 20 ms/frame");
        #[cfg(windows)]
        let ok = {
            use std::os::windows::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        #[cfg(unix)]
        let ok = {
            use std::os::unix::process::ExitStatusExt;
            std::process::ExitStatus::from_raw(0)
        };
        session.process_ended(
            Some(ok),
            false,
            crate::platform::ProcessPeak {
                ram_bytes: Some(5 << 30),
                vram_bytes: None,
            },
        );
        let record = session.finish(Finish {
            stopped_by_player: false,
            through_runner: false,
            record: SessionRecord {
                os: "windows".into(),
                vram: Some(12),
                ..Default::default()
            },
        });
        assert_eq!(record.starts, 2);
        assert_eq!(record.exit, crate::bench::session_record::ExitKind::Ok);
        assert_eq!(record.code, Some(0));
        assert!((299..=301).contains(&record.len), "{}", record.len);
        let fps = record.fps.as_ref().unwrap();
        assert_eq!((fps.n, fps.avg), (2, 40.0));
        assert_eq!(record.tel.as_ref().unwrap().dips, Some(0));
        // The peaks of every start, the larger of each; 11.5 of 12 GB is about the card's limit.
        assert_eq!(
            record.mem,
            crate::bench::session_record::MemPeak {
                ram: Some(5.0),
                vram: Some(11.5),
                vlim: Some(true)
            }
        );
        assert_eq!(record.os, "windows");
        assert_eq!(history.sessions("p"), vec![record.clone()]);
        // The text summary covers the whole Play as well.
        let next = history.start("p".into());
        assert_eq!(history.sessions("p").len(), 1);
        drop(next);
        // Saved with the settings, and only the last ones are kept.
        let saved: History =
            serde_json::from_str(&serde_json::to_string(&history).unwrap()).unwrap();
        assert_eq!(saved.sessions("p"), vec![record]);
        for _ in 0..session_record::KEPT + 3 {
            let session = history.start("p".into());
            session.finish(Finish {
                stopped_by_player: true,
                through_runner: false,
                record: SessionRecord::default(),
            });
        }
        let kept = history.sessions("p");
        assert_eq!(kept.len(), crate::bench::session_record::KEPT);
        assert!(kept
            .iter()
            .all(|r| r.exit == crate::bench::session_record::ExitKind::Stopped && r.fps.is_none()));
        assert!(history.sessions("unplayed").is_empty());
    }

    #[test]
    fn a_session_shows_its_numbers_while_it_runs() {
        let history = History::default();
        let session = history.start("channel".into());
        assert_eq!(session.so_far().fps, None);
        for fps in [40, 60] {
            session.observe(&format!("larp_gpu::host: {fps} fps, 20 ms/frame"));
        }
        let now = session.so_far();
        assert_eq!(now.at, session.at);
        assert_eq!(now.fps.map(|fps| (fps.n, fps.avg)), Some((2, 50.0)));
    }

    #[test]
    fn only_finite_renderer_measurements_count() {
        assert_eq!(renderer_fps("target 60 fps, 16.7 ms/frame"), None);
        assert_eq!(renderer_fps("victory_gpu::host: NaN fps, 0 ms/frame"), None);
        // The ROME VI runtime's line, as its play.log has it.
        let channel = "\x1b[2m2026-12-23T16:42:49.609934Z\x1b[0m \x1b[32m INFO\x1b[0m \x1b[2mlarp_gpu::host\x1b[0m\x1b[2m:\x1b[0m 57.1 fps, 17.5 ms/frame (0.3 ms preparing: copies 0.0 ms 0.0 MB), 1 draws/frame";
        assert_eq!(renderer_fps(channel), Some(57.1));
        assert_eq!(
            renderer_fps("larp_gpu::frame: 57.1 fps, 17.5 ms/frame"),
            None
        );
        assert_eq!(
            renderer_fps("victory_gpu::host: 20 fps, unknown ms/frame"),
            None
        );
        assert_eq!(
            renderer_fps("victory_gpu::host: 0.0 fps, 0.0 ms/frame"),
            Some(0.0)
        );
    }
}
