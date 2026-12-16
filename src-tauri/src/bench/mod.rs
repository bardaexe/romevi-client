// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The community benchmark: one play session as a "bench-v2" payload for the ROME VI portal,
//! the published aggregate of everyone's shared sessions, matched to this PC, and this PC's own
//! record of every session it measured.
//!
//! Each session of a channel build is kept on this PC (`<workspace>\bench\sessions.jsonl`,
//! [`keep`]) and, when it ends, sent to the portal under the player's signed-in ROME VI account
//! (romevi/account.rs), unless they turned Share play sessions off in Settings › Privacy
//! (launcher.rs `keep_and_share`). A session can also be shared from its report, which shows the
//! payload first, exactly as sent. The aggregate is public, read at most every 6 hours and kept
//! on disk. The portal's docs/bench.md has the rules; the checks here are the portal's, run on
//! the same shared fixtures (`bench/`), so a session the launcher sends is one the portal takes.
//!
//! - [`play_stats`]: the play statistics.
//! - [`session_record`]: one Play, measured.
//! - [`telemetry`]: build telemetry for the community benchmark.

pub(crate) mod play_stats;
pub(crate) mod session_record;
pub(crate) mod telemetry;

use crate::integrations::system::Vendor;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::Path;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The portal's aggregate.
pub(crate) const AGGREGATE_HTTP: crate::net::http::Http = crate::net::http::Http::total(20);

/// The payload's schema version.
pub(crate) const VERSION: u32 = 2;
/// The aggregate is asked for again at most this often.
const REFRESH: Duration = Duration::from_secs(6 * 3600);
/// After a request that got no aggregate, it is asked for again this much later.
const RETRY: Duration = Duration::from_secs(30 * 60);
/// The largest aggregate read.
const AGGREGATE_LIMIT: u64 = 8_000_000;
/// How many frame-rate bands a session has (play_stats' bands).
pub(crate) const BAND_COUNT: usize = 6;
/// Percent: the bands' shares add up to this.
const PERCENT: u32 = 100;
/// The bands may sum to this many points off 100 (each is rounded).
const BAND_SUM_SLACK: u32 = 1;
/// Payload numbers are rounded to a tenth: this many parts to one.
const TENTHS: f64 = 10.0;
/// The reading interval and the render scale are rounded to a hundredth: this many parts
/// to one.
const HUNDREDTHS: f64 = 100.0;
/// The longest reading interval the payload takes, in seconds.
const MAX_INTERVAL_SECS: f64 = 3600.0;
/// The lowest render scale the payload takes.
const MIN_SCALE: f64 = 0.25;
/// The highest render scale the payload takes.
const MAX_SCALE: f64 = 2.0;
/// How far a session's RAM peak may go above the PC's RAM, in GB (the schema's rule).
const RAM_PEAK_SLACK_GB: f64 = 8.0;
/// How far a session's video memory peak may go above the card's, in GB.
const VRAM_PEAK_SLACK_GB: f64 = 0.5;
/// The most characters of a short text: the launcher's version, the OS build, the driver,
/// the upscaler, the preset and the Agility SDK version.
const SHORT_TEXT_MAX: usize = 32;
/// The most characters of the build's or the renderer's version, and of one known-problem
/// or fix id.
const VERSION_TEXT_MAX: usize = 64;
/// The most characters of the GPU's or the CPU's name.
const NAME_TEXT_MAX: usize = 96;
/// The most characters of the MSAA setting.
const MSAA_TEXT_MAX: usize = 16;
/// The most known-problem or fix ids a payload carries.
const MAX_IDS: usize = 16;
/// The average may be this fraction of the 1% low at the least (rounding of both).
const AVG_UNDER_LOW: f64 = 0.99;
/// At most this many readings per reading interval fit the reading window, and this many
/// more.
const READINGS_PER_INTERVAL: f64 = 2.0;
/// The portal refuses a share whose sign-in has ended.
const UNAUTHORIZED: u16 = 401;
/// The aggregate did not change since the copy kept.
const NOT_MODIFIED: u16 = 304;
/// A bucket with the same ray tracing as wanted counts this much towards its fit.
const RAY_TRACING_SCORE: u32 = 2;
/// A bucket with the same upscaler as wanted counts this much towards its fit.
const UPSCALER_SCORE: u32 = 1;

/// The published aggregate, from the portal.
fn aggregate_url() -> String {
    format!(
        "{}/api/v1/bench/aggregate",
        crate::core::brand::portal_url()
    )
}

// --- The payload ------------------------------------------------------------------

/// The launch configuration, as far as the launcher set it; None: not known.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Cfg {
    pub rt: Option<bool>,
    /// The upscaler: "dlss-q", "fsr-b", "metalfx", "off"…
    pub up: Option<String>,
    pub fg: Option<bool>,
    pub preset: Option<String>,
    /// Render scale, 0.25 to 2.
    pub scale: Option<f64>,
    /// Series S mode.
    pub ss: Option<bool>,
    /// Memory saver level.
    pub msav: Option<String>,
}

/// The frame rate after the warm-up (play_stats.rs), in readings.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Fps {
    pub n: u64,
    /// Seconds into the session of the first and last reading counted.
    pub t0: u64,
    pub t1: u64,
    pub avg: f64,
    pub med: f64,
    pub p5: f64,
    pub p1: f64,
    /// Percent of readings in each of play_stats' bands, highest first.
    pub bands: [u32; BAND_COUNT],
    /// The median seconds between readings.
    pub iv: Option<f64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Mem {
    /// Peak RAM of the game's process, GB.
    pub ram: Option<f64>,
    /// Peak video memory sampled, GB (approximate).
    pub vram: Option<f64>,
    /// Video memory reached about the card's limit.
    pub vlim: Option<bool>,
}

/// What the build printed about itself; None: this build did not say.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Tel {
    pub rv: Option<String>,
    pub ttff: Option<f64>,
    pub shp: Option<f64>,
    pub pmade: Option<u64>,
    pub ploaded: Option<u64>,
    pub prej: Option<u64>,
    pub prefused: Option<u64>,
    pub mguard: Option<u64>,
    pub devrm: Option<u64>,
    pub dips: Option<u64>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct Diag {
    /// Known problems (known_problems.rs) that fired.
    pub kp: Vec<String>,
    /// Fixes applied this session.
    pub fix: Vec<String>,
    pub agi: Option<String>,
    /// How many VICTORY_ / KLBF_ switches the launcher set.
    pub sw: u32,
}

/// A "bench-v2" submission. The keys are short, as the portal stores them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Payload {
    pub v: u32,
    pub lv: String,
    /// The channel the build came from: "release", "beta", "alpha" or "dev".
    pub ch: String,
    pub b: String,
    /// The build's version as its channel feed names it.
    pub bv: Option<String>,
    pub os: String,
    pub osb: Option<String>,
    pub run: Option<String>,
    pub gpu: String,
    pub gvend: String,
    pub drv: Option<String>,
    pub vram: u32,
    pub ram: u32,
    pub cpu: String,
    pub cfg: Cfg,
    pub fps: Option<Fps>,
    pub len: u64,
    pub exit: String,
    pub mem: Mem,
    pub tel: Tel,
    pub diag: Diag,
}

/// One play session, as the launcher recorded it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Session {
    /// "git:" + 40 hex, or "zip:" + 64 hex.
    pub build: String,
    /// The build's version, when the launcher recorded it.
    pub version: Option<String>,
    pub cfg: Cfg,
    pub fps: Option<Fps>,
    pub len: u64,
    /// "ok", "crash", "stopped", "killed" or "unknown".
    pub exit: String,
    pub mem: Mem,
    pub tel: Tel,
    pub diag: Diag,
    /// macOS: "crossover", "wine" or "d3dmetal"; None native.
    pub run: Option<String>,
}

/// The PC the session ran on, as the launcher found it then.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pc {
    /// "windows", "macos" or "linux".
    pub os: String,
    pub os_build: Option<String>,
    /// The main card (system.rs `main_gpu`): its model, maker, video memory and driver.
    pub gpu: Option<String>,
    pub vendor: String,
    pub vram_gb: Option<f64>,
    pub driver: Option<String>,
    pub ram_gb: Option<f64>,
    pub cpu: Option<String>,
}

/// A session record (session_record.rs) as the payload's inputs; None without a build
/// identity, which a submission cannot do without.
pub(crate) fn from_record(
    record: &crate::bench::session_record::SessionRecord,
) -> Option<(Session, Pc)> {
    use crate::bench::session_record::ExitKind;
    let build = record.b.clone()?;
    let tel = record.tel.clone().unwrap_or_default();
    let diag = record.diag.clone().unwrap_or_default();
    let mut bands = [0u32; BAND_COUNT];
    let fps = record.fps.as_ref().map(|frames| {
        for (slot, value) in bands.iter_mut().zip(&frames.bands) {
            *slot = *value;
        }
        Fps {
            n: frames.n as u64,
            t0: frames.t0,
            t1: frames.t1,
            avg: frames.avg,
            med: frames.med,
            p5: frames.p5,
            p1: frames.p1,
            bands,
            iv: frames.iv,
        }
    });
    let session = Session {
        build,
        version: record.bv.clone(),
        cfg: Cfg {
            rt: record.cfg.rt,
            up: record.cfg.up.clone(),
            fg: record.cfg.fg,
            preset: record.cfg.preset.clone(),
            scale: record.cfg.scale,
            ss: record.cfg.ss,
            msav: record.cfg.msav.clone(),
        },
        fps,
        len: record.len,
        exit: match record.exit {
            ExitKind::Ok => "ok",
            ExitKind::Crash => "crash",
            ExitKind::Stopped => "stopped",
            ExitKind::Killed => "killed",
            ExitKind::Unknown => "unknown",
        }
        .to_string(),
        mem: Mem {
            ram: record.mem.ram,
            vram: record.mem.vram,
            vlim: record.mem.vlim,
        },
        tel: Tel {
            rv: tel.rv,
            ttff: tel.ttff,
            shp: tel.shp,
            pmade: tel.pmade.map(u64::from),
            ploaded: tel.ploaded.map(u64::from),
            prej: tel.prej.map(u64::from),
            prefused: tel.prefused.map(u64::from),
            mguard: tel.mguard.map(u64::from),
            devrm: tel.devrm.map(u64::from),
            dips: tel.dips.map(u64::from),
        },
        diag: Diag {
            kp: diag.kp.unwrap_or_default(),
            fix: diag.fix.unwrap_or_default(),
            agi: diag.agi,
            sw: diag.sw.unwrap_or(0),
        },
        run: record.run.clone(),
    };
    let pc = Pc {
        os: record.os.clone(),
        os_build: record.osb.clone(),
        gpu: record.gpu.clone(),
        vendor: record.gvend.clone(),
        vram_gb: record.vram.map(f64::from),
        driver: record.drv.clone(),
        ram_gb: record.ram.map(f64::from),
        cpu: record.cpu.clone(),
    };
    Some((session, pc))
}

/// The maker as the payload names it.
pub(crate) fn vendor_word(vendor: Vendor) -> &'static str {
    match vendor {
        Vendor::Nvidia => "nvidia",
        Vendor::Amd => "amd",
        Vendor::Intel => "intel",
        Vendor::Apple => "apple",
        Vendor::Other => "other",
    }
}

/// At most `max` characters of `text`, trimmed.
fn short(text: &str, max: usize) -> String {
    text.trim()
        .chars()
        .take(max)
        .collect::<String>()
        .trim()
        .to_string()
}

fn round1(value: f64) -> f64 {
    if value.is_finite() {
        (value * TENTHS).round() / TENTHS
    } else {
        0.0
    }
}

/// Bands summing to exactly 100 when they do not already sum to 100 ± 1: each band's share
/// rounded down, and the points left over to the largest remainders.
fn fix_bands(bands: [u32; BAND_COUNT]) -> [u32; BAND_COUNT] {
    let sum: u32 = bands.iter().sum();
    if sum == 0 || (PERCENT - BAND_SUM_SLACK..=PERCENT + BAND_SUM_SLACK).contains(&sum) {
        return bands;
    }
    let exact: Vec<f64> = bands
        .iter()
        .map(|band| *band as f64 * f64::from(PERCENT) / sum as f64)
        .collect();
    let mut out = [0u32; BAND_COUNT];
    for (slot, value) in out.iter_mut().zip(&exact) {
        *slot = value.floor() as u32;
    }
    let mut order: Vec<usize> = (0..BAND_COUNT).collect();
    order.sort_by(|left, right| {
        (exact[*right] - exact[*right].floor()).total_cmp(&(exact[*left] - exact[*left].floor()))
    });
    let left = PERCENT - out.iter().sum::<u32>();
    for i in order.into_iter().take(left as usize) {
        out[i] += 1;
    }
    out
}

/// An id as the schema takes it: letters, digits, `.`, `_` and `-`; anything else is `-`.
fn id_text(text: &str) -> String {
    text.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || matches!(character, '.' | '_' | '-') {
                character
            } else {
                '-'
            }
        })
        .collect()
}

/// An upscaler name as the schema takes it: lowercase letters, digits and `-`.
fn upscaler_text(text: &str) -> String {
    let lower: String = text
        .to_ascii_lowercase()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    lower.trim_start_matches('-').to_string()
}

/// The payload for `session` on `pc`, within the schema's bounds and with every text
/// through `crate::fix::report::scrub`, so no name or folder in `private` can reach it.
pub(crate) fn payload(
    session: &Session,
    pc: &Pc,
    channel: crate::online::feed::Channel,
    private: &[String],
) -> Payload {
    let clean = |text: &str, max: usize| short(&crate::fix::report::scrub(text, private), max);
    let clean_opt = |text: &Option<String>, max: usize| {
        text.as_deref()
            .map(|t| clean(t, max))
            .filter(|t| !t.is_empty())
    };
    // The totals as the payload states them (whole GB within the schema's range): the peaks
    // are checked against these, not against the unrounded ones.
    let ram_total = pc.ram_gb.unwrap_or(0.0).round().clamp(1.0, MAX_RAM_GB);
    let vram_total = pc.vram_gb.unwrap_or(0.0).round().clamp(0.0, MAX_VRAM_GB);
    let len = session.len.min(MAX_SECONDS);
    // A frame rate above the schema's 1000 (an uncapped menu) is counted as 1000.
    let rate = |value: f64| round1(value).clamp(0.0, MAX_FPS);
    let fps = session
        .fps
        .as_ref()
        .filter(|frames| frames.n > 0)
        .map(|frames| {
            let (med, five_percent_low, one_percent_low) =
                (rate(frames.med), rate(frames.p5), rate(frames.p1));
            // Rounding must keep the lows in order.
            let five_percent_low = five_percent_low.min(med);
            Fps {
                n: frames.n.min(MAX_COUNT),
                t0: frames.t0.min(len + 1).min(MAX_SECONDS),
                // The last reading counted is within the session (a second of slack).
                t1: frames.t1.max(frames.t0).min(len + 1).min(MAX_SECONDS),
                avg: rate(frames.avg),
                med,
                p5: five_percent_low,
                p1: one_percent_low.min(five_percent_low),
                bands: fix_bands(frames.bands),
                // Rounded down, so the reading-count check is never tighter than the measurement;
                // under 0.01 s it says nothing.
                iv: frames
                    .iv
                    .filter(|seconds| seconds.is_finite() && *seconds <= MAX_INTERVAL_SECS)
                    .map(|seconds| (seconds * HUNDREDTHS).floor() / HUNDREDTHS)
                    .filter(|seconds| *seconds > 0.0),
            }
        });
    let gigabytes = |amount: Option<f64>, limit: f64| {
        amount
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(|value| round1(value.min(limit)))
    };
    let count = |amount: Option<u64>, max: u64| amount.map(|value| value.min(max));
    let seconds = |amount: Option<f64>| {
        amount
            .filter(|value| value.is_finite() && *value >= 0.0)
            .map(round1)
            .filter(|value| *value <= MAX_TEL_SECONDS)
    };
    let ids = |list: &[String]| -> Vec<String> {
        list.iter()
            .map(|id| id_text(&clean(id, VERSION_TEXT_MAX)))
            .filter(|id| !id.is_empty())
            .take(MAX_IDS)
            .collect()
    };
    // Dips are readings: none without readings, at most all of them.
    let dips = match &fps {
        None => session.tel.dips.filter(|d| *d == 0),
        Some(frames) => session.tel.dips.map(|d| d.min(frames.n)),
    };
    let tel = &session.tel;
    let cfg = &session.cfg;
    Payload {
        v: VERSION,
        lv: short(env!("CARGO_PKG_VERSION"), SHORT_TEXT_MAX),
        ch: channel.id().to_string(),
        b: session.build.clone(),
        bv: session
            .version
            .as_deref()
            .map(|version| short(version, VERSION_TEXT_MAX))
            .filter(|version| {
                !version.is_empty()
                    && version
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '_' | '-'))
            }),
        os: match pc.os.as_str() {
            os @ ("windows" | "macos" | "linux") => os.to_string(),
            _ => "linux".to_string(),
        },
        osb: clean_opt(&pc.os_build, SHORT_TEXT_MAX),
        // A runner only on a Mac.
        run: session.run.clone().filter(|run| {
            pc.os == "macos" && matches!(run.as_str(), "crossover" | "wine" | "d3dmetal")
        }),
        gpu: pc
            .gpu
            .as_deref()
            .map(|gpu| clean(gpu, NAME_TEXT_MAX))
            .filter(|gpu| !gpu.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        gvend: match pc.vendor.as_str() {
            vendor @ ("nvidia" | "amd" | "intel" | "apple") => vendor.to_string(),
            _ => "other".to_string(),
        },
        drv: clean_opt(&pc.driver, SHORT_TEXT_MAX),
        vram: vram_total as u32,
        ram: ram_total as u32,
        cpu: pc
            .cpu
            .as_deref()
            .map(|cpu| clean(cpu, NAME_TEXT_MAX))
            .filter(|cpu| !cpu.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        cfg: Cfg {
            rt: cfg.rt,
            up: clean_opt(&cfg.up, SHORT_TEXT_MAX)
                .map(|up| upscaler_text(&up))
                .filter(|up| !up.is_empty()),
            fg: cfg.fg,
            preset: clean_opt(&cfg.preset, SHORT_TEXT_MAX),
            scale: cfg
                .scale
                .filter(|scale| scale.is_finite())
                .map(|scale| (scale.clamp(MIN_SCALE, MAX_SCALE) * HUNDREDTHS).round() / HUNDREDTHS),
            ss: cfg.ss,
            msav: clean_opt(&cfg.msav, MSAA_TEXT_MAX),
        },
        fps,
        len,
        exit: match session.exit.as_str() {
            exit @ ("ok" | "crash" | "stopped" | "killed") => exit.to_string(),
            _ => "unknown".to_string(),
        },
        mem: Mem {
            ram: gigabytes(session.mem.ram, ram_total + RAM_PEAK_SLACK_GB),
            vram: gigabytes(session.mem.vram, vram_total + VRAM_PEAK_SLACK_GB),
            vlim: session.mem.vlim,
        },
        tel: Tel {
            rv: clean_opt(&tel.rv, VERSION_TEXT_MAX),
            // A first frame after the session ended is a misreading: not known.
            ttff: seconds(tel.ttff).filter(|amount| *amount <= (len + 1) as f64),
            shp: seconds(tel.shp),
            pmade: count(tel.pmade, MAX_COUNT),
            ploaded: count(tel.ploaded, MAX_COUNT),
            prej: count(tel.prej, MAX_COUNT),
            prefused: count(tel.prefused, MAX_COUNT),
            mguard: count(tel.mguard, MAX_COUNT),
            devrm: count(tel.devrm, MAX_DEVICE_LOST),
            // Dips are readings: none without readings, at most all of them.
            dips,
        },
        diag: Diag {
            kp: ids(&session.diag.kp),
            fix: ids(&session.diag.fix),
            agi: clean_opt(&session.diag.agi, SHORT_TEXT_MAX),
            sw: session.diag.sw.min(MAX_SWITCHES),
        },
    }
}

// --- Checking a payload (the schema's rules, as the portal checks them) --------------

/// The schema, as the portal serves it (`bench/bench-v2.schema.json` is a copy).
const SCHEMA: &str = include_str!("../../bench/bench-v2.schema.json");
/// The largest payload text the portal takes, in UTF-8 bytes.
pub(crate) const MAX_BYTES: usize = 8192;
/// The lowest and highest frame rate of each band, in play_stats.rs BANDS order.
const BAND_FLOORS: [f64; BAND_COUNT] = [60.0, 30.0, 20.0, 10.0, 5.0, 0.0];
const BAND_CEILINGS: [f64; BAND_COUNT] = [1000.0, 60.0, 30.0, 20.0, 10.0, 5.0];
/// Tolerance for values rounded to one decimal.
const ROUNDING: f64 = 0.05 + 1e-9;
/// The schema's upper bounds that a measurement can exceed (`payload` keeps within them).
const MAX_FPS: f64 = 1000.0;
const MAX_RAM_GB: f64 = 4096.0;
const MAX_VRAM_GB: f64 = 256.0;
const MAX_SECONDS: u64 = 31_536_000;
const MAX_TEL_SECONDS: f64 = 86_400.0;
const MAX_COUNT: u64 = 10_000_000;
const MAX_DEVICE_LOST: u64 = 1000;
const MAX_SWITCHES: u32 = 1000;

/// Why the portal would refuse a payload: its code (as in the shared fixtures' names,
/// `invalid/<code>--<name>.json`) and a detail in English, for logs and tests.
#[derive(Debug, PartialEq)]
pub(crate) struct Refusal {
    pub code: &'static str,
    pub detail: String,
}

fn refuse<T>(code: &'static str, detail: impl Into<String>) -> Result<T, Refusal> {
    Err(Refusal {
        code,
        detail: detail.into(),
    })
}

fn schema() -> &'static Value {
    static PARSED: OnceLock<Value> = OnceLock::new();
    PARSED.get_or_init(|| serde_json::from_str(SCHEMA).expect("the bundled schema is JSON"))
}

/// The schema's `pattern`, compiled once each.
fn pattern(source: &str) -> Option<regex::Regex> {
    static CACHE: OnceLock<Mutex<BTreeMap<String, regex::Regex>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap();
    if let Some(cached) = cache.get(source) {
        return Some(cached.clone());
    }
    let compiled = regex::Regex::new(source).ok()?;
    cache.insert(source.to_string(), compiled.clone());
    Some(compiled)
}

fn type_matches(value: &Value, type_name: &str) -> bool {
    match type_name {
        "null" => value.is_null(),
        "boolean" => value.is_boolean(),
        "string" => value.is_string(),
        "array" => value.is_array(),
        "object" => value.is_object(),
        "integer" => {
            value.is_i64() || value.is_u64() || value.as_f64().is_some_and(|x| x.fract() == 0.0)
        }
        "number" => value.is_number(),
        _ => false,
    }
}

/// The subset of JSON Schema the bench schema uses, in the order the Action walks it.
fn walk(schema: &Value, value: &Value, path: &str) -> Result<(), Refusal> {
    let at = if path.is_empty() { "(root)" } else { path };
    if let Some(constant) = schema.get("const") {
        if value != constant {
            return refuse(
                if path == "v" { "version" } else { "range" },
                format!("{at} must be {constant}"),
            );
        }
    }
    if let Some(list) = schema.get("enum").and_then(Value::as_array) {
        if !list.contains(value) {
            return refuse("range", format!("{at} is not one of the allowed values"));
        }
    }
    if let Some(kind) = schema.get("type") {
        let types: Vec<&str> = match kind {
            Value::String(kind) => vec![kind.as_str()],
            Value::Array(list) => list.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        if !types.iter().any(|t| type_matches(value, t)) {
            return refuse("type", format!("{at} must be {}", types.join(" or ")));
        }
    }
    let num = |key: &str| schema.get(key).and_then(Value::as_f64);
    match value {
        Value::Null => return Ok(()),
        Value::Number(json_number) => {
            let number = json_number.as_f64().unwrap_or(f64::NAN);
            if !number.is_finite() {
                return refuse("range", format!("{at} must be finite"));
            }
            if num("minimum").is_some_and(|m| number < m)
                || num("exclusiveMinimum").is_some_and(|m| number <= m)
                || num("maximum").is_some_and(|m| number > m)
            {
                return refuse("range", format!("{at} is out of range"));
            }
        }
        Value::String(text) => {
            let length = text.chars().count() as f64;
            if num("minLength").is_some_and(|m| length < m) {
                return refuse("range", format!("{at} is too short"));
            }
            if num("maxLength").is_some_and(|m| length > m) {
                return refuse("range", format!("{at} is too long"));
            }
            if let Some(source) = schema.get("pattern").and_then(Value::as_str) {
                if !pattern(source).is_some_and(|re| re.is_match(text)) {
                    return refuse("range", format!("{at} is not in the allowed form"));
                }
            }
        }
        Value::Array(items) => {
            let count = items.len() as f64;
            if num("minItems").is_some_and(|m| count < m)
                || num("maxItems").is_some_and(|m| count > m)
            {
                return refuse("range", format!("{at} has the wrong number of items"));
            }
            if let Some(item) = schema.get("items") {
                for (i, element) in items.iter().enumerate() {
                    walk(item, element, &format!("{path}[{i}]"))?;
                }
            }
        }
        Value::Object(map) => {
            for key in schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let key = key.as_str().unwrap_or_default();
                if !map.contains_key(key) {
                    let dot = if path.is_empty() { "" } else { "." };
                    return refuse("missing-field", format!("{path}{dot}{key} is missing"));
                }
            }
            let properties = schema.get("properties").and_then(Value::as_object);
            if schema.get("additionalProperties") == Some(&Value::Bool(false))
                && map
                    .keys()
                    .any(|k| !properties.is_some_and(|p| p.contains_key(k)))
            {
                return refuse(
                    "unknown-field",
                    format!("{at} has a field that bench-v2 does not define"),
                );
            }
            // In the schema's document order, as the Action walks it (serde_json's map is
            // sorted by key): `required` lists every property in that order.
            let order: Vec<&str> = schema
                .get("required")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .chain(
                    properties
                        .into_iter()
                        .flat_map(|p| p.keys().map(String::as_str)),
                )
                .collect();
            let mut walked = std::collections::BTreeSet::new();
            for key in order {
                if !walked.insert(key) {
                    continue;
                }
                let Some(sub) = properties.and_then(|p| p.get(key)) else {
                    continue;
                };
                if let Some(value) = map.get(key) {
                    let inner = if path.is_empty() {
                        key.to_string()
                    } else {
                        format!("{path}.{key}")
                    };
                    walk(sub, value, &inner)?;
                }
            }
        }
        Value::Bool(_) => {}
    }
    Ok(())
}

/// The lowest and highest average the bands allow: each band's true share is within one
/// point of its shown percentage.
fn avg_bounds(bands: &[f64]) -> (f64, f64) {
    let point = f64::from(BAND_SUM_SLACK);
    let percent = f64::from(PERCENT);
    let lows: Vec<f64> = bands
        .iter()
        .map(|shown| ((shown - point) / percent).max(0.0))
        .collect();
    let highs: Vec<f64> = bands
        .iter()
        .map(|shown| ((shown + point) / percent).min(1.0))
        .collect();
    let extreme = |values: &[f64; BAND_COUNT], order: [usize; BAND_COUNT]| {
        let mut share = lows.clone();
        let mut left = 1.0 - share.iter().sum::<f64>();
        for i in order {
            let add = (highs[i] - share[i]).min(left.max(0.0));
            share[i] += add;
            left -= add;
        }
        share
            .iter()
            .zip(values)
            .map(|(part, value)| part * value)
            .sum::<f64>()
    };
    (
        extreme(&BAND_FLOORS, [5, 4, 3, 2, 1, 0]),
        extreme(&BAND_CEILINGS, [0, 1, 2, 3, 4, 5]),
    )
}

/// Whether the portal would accept `v` as "bench-v2": the schema, then the rules
/// across fields, in its order, stopping at the first refusal.
pub(crate) fn validate(value: &Value) -> Result<(), Refusal> {
    if !value.is_object() {
        return refuse("not-object", "payload is not a JSON object");
    }
    if value.get("v").is_none() {
        return refuse("missing-field", "v is missing");
    }
    if value["v"] != VERSION {
        return refuse("version", "v must be 2");
    }
    walk(schema(), value, "")?;
    let fps_of = |k: &str| value["fps"][k].as_f64().unwrap_or(0.0);
    let len = value["len"].as_f64().unwrap_or(0.0);
    if value["fps"].is_object() {
        if fps_of("p1") > fps_of("p5") || fps_of("p5") > fps_of("med") {
            return refuse("lows-order", "fps.p1 <= fps.p5 <= fps.med does not hold");
        }
        let bands: Vec<f64> = value["fps"]["bands"]
            .as_array()
            .map(|bands| bands.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        let sum: f64 = bands.iter().sum();
        let (percent, slack) = (f64::from(PERCENT), f64::from(BAND_SUM_SLACK));
        if !(percent - slack..=percent + slack).contains(&sum) {
            return refuse("bands-sum", format!("fps.bands sum to {sum}"));
        }
        let (min, max) = avg_bounds(&bands);
        if fps_of("avg") < min - ROUNDING
            || fps_of("avg") > max + ROUNDING
            || fps_of("avg") < fps_of("p1") * AVG_UNDER_LOW - ROUNDING
        {
            return refuse("avg-bounds", "fps.avg is outside what the bands allow");
        }
        if fps_of("t1") < fps_of("t0") || fps_of("t1") > len + 1.0 {
            return refuse("reading-window", "fps.t0 / fps.t1 do not fit the session");
        }
        if let Some(interval) = value["fps"]["iv"].as_f64() {
            if fps_of("n")
                > READINGS_PER_INTERVAL * (fps_of("t1") - fps_of("t0") + 1.0) / interval
                    + READINGS_PER_INTERVAL
            {
                return refuse("reading-count", "fps.n is too high for the reading window");
            }
        }
    }
    if value["mem"]["ram"]
        .as_f64()
        .is_some_and(|peak| peak > value["ram"].as_f64().unwrap_or(0.0) + RAM_PEAK_SLACK_GB)
    {
        return refuse("mem-ram", "mem.ram is above ram + 8 GB");
    }
    if value["mem"]["vram"]
        .as_f64()
        .is_some_and(|peak| peak > value["vram"].as_f64().unwrap_or(0.0) + VRAM_PEAK_SLACK_GB)
    {
        return refuse("mem-vram", "mem.vram is above vram + 0.5 GB");
    }
    if let Some(dips) = value["tel"]["dips"].as_f64() {
        if (!value["fps"].is_object() && dips > 0.0)
            || (value["fps"].is_object() && dips > fps_of("n"))
        {
            return refuse("tel-counts", "tel.dips does not fit the readings");
        }
    }
    if value["tel"]["ttff"].as_f64().is_some_and(|t| t > len + 1.0) {
        return refuse("tel-counts", "tel.ttff is after the end of the session");
    }
    if !value["run"].is_null() && value["os"] != "macos" {
        return refuse("runner-os", "run is set but os is not macos");
    }
    Ok(())
}

/// The same for payload text, as sent.
pub(crate) fn validate_text(text: &str) -> Result<(), Refusal> {
    if text.len() > MAX_BYTES {
        return refuse(
            "too-large",
            format!("payload is larger than {MAX_BYTES} bytes"),
        );
    }
    let value: Value = match serde_json::from_str(text) {
        Ok(value) => value,
        Err(_) => return refuse("not-json", "payload is not valid JSON"),
    };
    validate(&value)
}

// --- Sharing --------------------------------------------------------------------

/// What the share dialog shows before anything is sent.
#[derive(Serialize)]
pub(crate) struct Preview {
    /// The payload on one line: exactly what is sent.
    pub payload: String,
    /// The same, indented, for reading.
    pub pretty: String,
}

pub(crate) fn preview(payload: &Payload) -> Preview {
    Preview {
        payload: serde_json::to_string(payload).unwrap_or_default(),
        pretty: serde_json::to_string_pretty(payload).unwrap_or_default(),
    }
}

/// Where the portal counts a shared session (its `row`).
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Placement {
    pub channel: String,
    pub build: String,
    pub gpu: String,
    pub n: u32,
    pub pcs: u32,
    pub level: String,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Sent {
    pub row: Option<Placement>,
    /// A session already shared under the same build and setup was replaced.
    #[serde(default)]
    pub replaced: bool,
}

/// The sentence for a refusal the portal gives about the account (its codes, docs/bench.md).
fn refusal_text(code: &str, message: String) -> String {
    match code {
        "untrusted" => {
            msg_str!("Confirm your email on the ROME VI portal to share sessions.").into()
        }
        "account-age" => {
            msg_str!("Your ROME VI account can share sessions once it is a week old.").into()
        }
        "excluded" => msg_str!("This account's benchmark sessions are no longer accepted.").into(),
        "duplicate" => msg_str!("Another account already shared exactly these readings.").into(),
        "channel" => msg_str!("Only developer accounts share Dev sessions.").into(),
        "rate_limited" => {
            msg_str!("Too many sessions shared at once. Try again in a minute.").into()
        }
        _ => msg!("The ROME VI portal refused this session: {message}"),
    }
}

/// Sends `payload` (as the preview showed it) for the signed-in account. Blocks on the network:
/// call it without the launcher's lock.
pub(crate) fn send(payload: &str) -> Result<Sent, String> {
    // A payload the portal would refuse is not sent (a measurement bug, not the player's doing).
    if let Err(refusal) = validate_text(payload) {
        let reason = refusal.detail;
        return Err(msg!("This session can't be shared: {reason}."));
    }
    let token = crate::online::account::token().ok_or_else(|| {
        msg_str!("Sign in to your ROME VI account to share sessions.").to_string()
    })?;
    let response = crate::online::account::agent()
        .post(&format!(
            "{}/api/v1/bench",
            crate::core::brand::portal_url()
        ))
        .set("Authorization", &format!("Bearer {token}"))
        .set("Content-Type", "application/json")
        .send_string(payload);
    match response {
        Ok(response) => response.into_json::<Sent>().map_err(|e| e.to_string()),
        Err(ureq::Error::Status(UNAUTHORIZED, _)) => {
            crate::online::account::forget();
            Err(msg_str!("Your sign-in has ended. Sign in again to share sessions.").into())
        }
        Err(ureq::Error::Status(_, response)) => {
            let body: Value = response.into_json().unwrap_or(Value::Null);
            let code = body["error"]["code"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            let message = body["error"]["message"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            Err(refusal_text(&code, message))
        }
        Err(error) => Err(msg!("Could not reach the ROME VI portal: {e}", e = error)),
    }
}

// --- This PC's own sessions -------------------------------------------------------------

/// Every measured session, one JSON line each, in the order they ended.
const HISTORY: &str = "sessions.jsonl";
/// The file stops growing at this size (about 20,000 sessions).
const HISTORY_LIMIT: u64 = 40 << 20;

/// What became of a session's sending, as kept with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) enum Shared {
    /// The portal took it.
    Sent,
    /// The player turned sharing off.
    Off,
    /// Not a channel build: nothing to share it with.
    NotChannel,
    /// No ROME VI sign-in in the launcher.
    NotSignedIn,
    /// The build was not recorded, so the session has no identity.
    NoBuild,
    /// The portal (or its rules, checked here first) refused it, or could not be reached.
    Refused(String),
}

impl Shared {
    /// The line the job's log gets, when there is something to say.
    pub(crate) fn log_line(&self) -> Option<String> {
        match self {
            Shared::Sent => Some("Session shared with the ROME VI portal's benchmark.".into()),
            Shared::NotSignedIn => Some(
                "Session kept on this PC; not shared: the launcher is not signed in to ROME VI."
                    .into(),
            ),
            Shared::Refused(why) => Some(format!("Session kept on this PC; not shared: {why}")),
            Shared::Off | Shared::NotChannel | Shared::NoBuild => None,
        }
    }
}

/// Sends `record` of a `channel` build to the portal, for the signed-in account.
pub(crate) fn share_record(
    record: &crate::bench::session_record::SessionRecord,
    channel: crate::online::feed::Channel,
    private: &[String],
) -> Shared {
    let Some((session, pc)) = from_record(record) else {
        return Shared::NoBuild;
    };
    if crate::online::account::token().is_none() {
        return Shared::NotSignedIn;
    }
    let text = match serde_json::to_string(&payload(&session, &pc, channel, private)) {
        Ok(text) => text,
        Err(error) => return Shared::Refused(error.to_string()),
    };
    match send(&text) {
        Ok(_) => Shared::Sent,
        Err(why) => Shared::Refused(why),
    }
}

/// One kept session: the project it was played with (launcher.rs `project_key`), its record,
/// and whether it was shared.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    pub key: String,
    pub record: crate::bench::session_record::SessionRecord,
    pub shared: Shared,
}

/// Adds `kept` to the history in `dir`.
pub(crate) fn keep(dir: &Path, kept: &Kept) -> std::io::Result<()> {
    use std::io::Write;
    std::fs::create_dir_all(dir)?;
    let path = dir.join(HISTORY);
    if std::fs::metadata(&path).is_ok_and(|m| m.len() > HISTORY_LIMIT) {
        return Ok(());
    }
    let mut line = serde_json::to_string(kept).map_err(std::io::Error::other)?;
    line.push('\n');
    std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)?
        .write_all(line.as_bytes())
}

/// The kept sessions of the project `key`, oldest first. A line that does not read is passed over.
pub(crate) fn kept(dir: &Path, key: &str) -> Vec<Kept> {
    std::fs::read_to_string(dir.join(HISTORY))
        .unwrap_or_default()
        .lines()
        .filter_map(|line| serde_json::from_str::<Kept>(line).ok())
        .filter(|k| k.key == key)
        .collect()
}

/// Every kept session of a project, summed up for the player.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Mine {
    pub sessions: usize,
    /// Sessions with frame-rate readings.
    pub measured: usize,
    /// Seconds played over all of them.
    pub played: u64,
    /// The median of the sessions' median frame rates, and the highest and lowest of them.
    pub fps_med: Option<f64>,
    pub fps_best: Option<f64>,
    pub fps_worst: Option<f64>,
    /// The median of the sessions' 1 % lows.
    pub fps_low: Option<f64>,
    /// The most memory and video memory a session used.
    pub ram_peak: Option<f64>,
    pub vram_peak: Option<f64>,
    pub crashes: usize,
    pub shared: usize,
    /// When the first and the last kept session started (seconds since 1970).
    pub first: Option<u64>,
    pub last: Option<u64>,
}

fn median(values: &mut [f64]) -> Option<f64> {
    if values.is_empty() {
        return None;
    }
    values.sort_by(f64::total_cmp);
    let mid = values.len() / 2;
    Some(if values.len() % 2 == 0 {
        round1((values[mid - 1] + values[mid]) / 2.0)
    } else {
        round1(values[mid])
    })
}

/// The summary of `kept`.
pub(crate) fn mine(kept: &[Kept]) -> Mine {
    use crate::bench::session_record::ExitKind;
    let mut meds: Vec<f64> = kept
        .iter()
        .filter_map(|k| k.record.fps.as_ref().map(|f| f.med))
        .collect();
    let mut lows: Vec<f64> = kept
        .iter()
        .filter_map(|k| k.record.fps.as_ref().map(|f| f.p1))
        .collect();
    let most = |values: Vec<f64>| values.into_iter().reduce(f64::max);
    Mine {
        sessions: kept.len(),
        measured: meds.len(),
        played: kept.iter().map(|k| k.record.len).sum(),
        fps_best: most(meds.clone()).map(round1),
        fps_worst: meds.iter().copied().reduce(f64::min).map(round1),
        fps_med: median(&mut meds),
        fps_low: median(&mut lows),
        ram_peak: most(kept.iter().filter_map(|k| k.record.mem.ram).collect()),
        vram_peak: most(kept.iter().filter_map(|k| k.record.mem.vram).collect()),
        crashes: kept
            .iter()
            .filter(|k| k.record.exit == ExitKind::Crash)
            .count(),
        shared: kept.iter().filter(|k| k.shared == Shared::Sent).count(),
        first: kept.iter().map(|k| k.record.at).min(),
        last: kept.iter().map(|k| k.record.at).max(),
    }
}

// --- The aggregate -----------------------------------------------------------------

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct Aggregate {
    #[serde(default)]
    pub v: u32,
    #[serde(default)]
    pub generated: Option<String>,
    #[serde(default)]
    pub threshold: Threshold,
    /// GPU model ("RTX 4070") to its tier ("RTX 4070 / 3080 tier").
    #[serde(default)]
    pub tiers: BTreeMap<String, String>,
    #[serde(default)]
    pub channels: BTreeMap<String, ChannelData>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Threshold {
    pub early: u32,
    pub accounts: u32,
    pub pcs: u32,
}

/// The portal's threshold when the aggregate states none: its `early` count.
const THRESHOLD_EARLY: u32 = 2;
/// The portal's threshold when the aggregate states none: how many accounts.
const THRESHOLD_ACCOUNTS: u32 = 5;
/// The portal's threshold when the aggregate states none: how many PCs.
const THRESHOLD_PCS: u32 = 3;

impl Default for Threshold {
    fn default() -> Self {
        Self {
            early: THRESHOLD_EARLY,
            accounts: THRESHOLD_ACCOUNTS,
            pcs: THRESHOLD_PCS,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ChannelData {
    #[serde(default)]
    pub builds: BTreeMap<String, BuildData>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct BuildData {
    /// The newest version the build's sessions named.
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub buckets: Vec<Bucket>,
}

/// A bucket's configuration; None: not known or any.
#[derive(Clone, Debug, Default, PartialEq, Deserialize, Serialize)]
pub(crate) struct BucketCfg {
    #[serde(default)]
    pub rt: Option<bool>,
    #[serde(default)]
    pub up: Option<String>,
    #[serde(default)]
    pub fg: Option<bool>,
    #[serde(default)]
    pub run: Option<String>,
    #[serde(default)]
    pub os: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Bucket {
    #[serde(default)]
    pub cfg: BucketCfg,
    #[serde(default)]
    pub gpu: String,
    #[serde(default)]
    pub n: u32,
    #[serde(default)]
    pub pcs: u32,
    /// "none", "early" or "full".
    #[serde(default)]
    pub level: String,
    #[serde(default)]
    pub fps: Option<BucketFps>,
    #[serde(default)]
    pub hours: Option<f64>,
    #[serde(default)]
    pub crashes_per_hour: Option<f64>,
    #[serde(default)]
    pub mem: Option<BucketMem>,
    #[serde(default)]
    pub tel: Option<BucketTel>,
    /// Known problems by share of contributors; null for a bucket without numbers.
    #[serde(default)]
    pub kp: Option<BTreeMap<String, f64>>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct BucketFps {
    pub med: f64,
    pub iqr: [f64; 2],
    pub p1: f64,
    #[serde(default)]
    pub n: u32,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct BucketMem {
    #[serde(default)]
    pub ram_med: Option<f64>,
    #[serde(default)]
    pub ram_p90: Option<f64>,
    #[serde(default)]
    pub vram_med: Option<f64>,
    #[serde(default)]
    pub vram_p90: Option<f64>,
    #[serde(default)]
    pub vram_limit_share: Option<f64>,
}

#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct BucketTel {
    #[serde(default)]
    pub ttff_med: Option<f64>,
    #[serde(default)]
    pub pcache_hit_med: Option<f64>,
    #[serde(default)]
    pub prefused_share: Option<f64>,
    #[serde(default)]
    pub devrm_per_hour: Option<f64>,
    #[serde(default)]
    pub dips_per_hour_med: Option<f64>,
}

/// A GPU's model as the aggregate files it ("NVIDIA GeForce RTX 4070" is "RTX 4070"), by the
/// benchmark repo's rule (lib/gpu.mjs, checked against `bench/gpu-normalise.json`): remove
/// (R), (TM), (C) in any case and ® ™ ©; cut at the first "/"; remove every bracketed group;
/// drop the maker's and filler words and memory sizes ("12GB"); Max-Q and Mobile mean Laptop,
/// kept once at the end; some words get a fixed case; with nothing left, the text before the
/// word step is used instead.
pub(crate) fn gpu_model(name: &str) -> String {
    const DROP: [&str; 13] = [
        "nvidia", "geforce", "amd", "ati", "radeon", "intel", "apple", "mesa", "gpu", "graphics",
        "series", "with", "design",
    ];
    const CASE: [&str; 14] = [
        "RTX", "GTX", "GT", "RX", "XT", "XTX", "GRE", "Ti", "Super", "Laptop", "Arc", "Pro", "Max",
        "Ultra",
    ];
    // One pass each, in lib/gpu.mjs's order.
    static MARKS: OnceLock<regex::Regex> = OnceLock::new();
    let marks = MARKS.get_or_init(|| regex::Regex::new(r"\(([rR]|[tT][mM]|[cC])\)").unwrap());
    let mut text = marks.replace_all(name, "").replace(['®', '™', '©'], "");
    if let Some(slash) = text.find('/') {
        text.truncate(slash);
    }
    // Every innermost bracketed group, in one pass, as lib/gpu.mjs's `\([^()]*\)` replacement
    // does: an outer group around one ("(a (b) c)") and an unmatched bracket are kept.
    static GROUP: OnceLock<regex::Regex> = OnceLock::new();
    let group = GROUP.get_or_init(|| regex::Regex::new(r"\([^()]*\)").unwrap());
    let text = group.replace_all(&text, " ");
    let cleaned: Vec<&str> = text.split_whitespace().collect();
    let mut laptop = false;
    let mut out: Vec<String> = Vec::new();
    for token in &cleaned {
        let lower = token.to_ascii_lowercase();
        let memory = lower
            .strip_suffix("gb")
            .is_some_and(|digits| !digits.is_empty() && digits.bytes().all(|b| b.is_ascii_digit()));
        if DROP.contains(&lower.as_str()) || memory {
            continue;
        }
        if matches!(lower.as_str(), "max-q" | "mobile" | "laptop") {
            laptop = true;
            continue;
        }
        let fixed = CASE.iter().find(|c| c.to_ascii_lowercase() == lower);
        out.push(fixed.map_or_else(|| token.to_string(), |c| c.to_string()));
    }
    if laptop && !out.is_empty() {
        out.push("Laptop".to_string());
    }
    if out.is_empty() {
        cleaned.join(" ")
    } else {
        out.join(" ")
    }
}

// The class a model is filed under in a bucket.
pub(crate) fn gpu_class(model: &str) -> String {
    format!("{model} class")
}

/// The configuration a bucket is chosen by: the player's last one.
#[derive(Clone, Debug, Default, Deserialize, Serialize)]
pub(crate) struct Wanted {
    pub rt: Option<bool>,
    pub up: Option<String>,
    pub fg: Option<bool>,
    pub run: Option<String>,
}

/// How well `bucket` fits `wanted`, or None when it must not be shown for it: another
/// system, runner or frame generation is a different population.
fn fit(bucket: &BucketCfg, wanted: &Wanted, os: &str) -> Option<u32> {
    if bucket.os.as_deref().is_some_and(|o| o != os) {
        return None;
    }
    if bucket.run != wanted.run {
        return None;
    }
    if bucket.fg.unwrap_or(false) != wanted.fg.unwrap_or(false) {
        return None;
    }
    let mut score = 0;
    if wanted.rt.is_some() && bucket.rt == wanted.rt {
        score += RAY_TRACING_SCORE;
    }
    if wanted.up.is_some() && bucket.up == wanted.up {
        score += UPSCALER_SCORE;
    }
    Some(score)
}

/// One build's numbers for one GPU class.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BuildRow {
    /// "git:…" or "zip:…".
    pub build: String,
    /// Its version, when the aggregate knows it.
    pub version: Option<String>,
    /// The installed build.
    pub yours: bool,
    #[serde(flatten)]
    pub bucket: Bucket,
}

#[derive(Clone, Debug, Serialize)]
pub(crate) struct ClassView {
    /// "RTX 4070 class" or a tier.
    pub gpu: String,
    /// Builds with a bucket for this class, the installed one first, then by players.
    pub rows: Vec<BuildRow>,
}

/// What "Players with a card like yours" shows for one channel.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct CommunityView {
    /// "missing": no aggregate yet; "ready".
    pub status: &'static str,
    /// Still asking for a newer aggregate.
    pub fetching: bool,
    pub generated: Option<String>,
    pub threshold: Threshold,
    /// The player's GPU class, and whether a bucket is filed under it or its tier.
    pub your_class: Option<String>,
    /// "model", "tier" or none (no bucket for this card).
    pub matched: Option<&'static str>,
    /// Index in `classes` of the player's class.
    pub yours: Option<usize>,
    pub classes: Vec<ClassView>,
}

/// The channel's buckets, by GPU class, for the player's configuration. `channel` is the
/// payload's `ch`; `build` the installed build ("zip:…"/"git:…"), also found under another
/// channel (a Beta build promoted to Release unchanged).
pub(crate) fn community(
    agg: Option<&Aggregate>,
    channel: &str,
    build: Option<&str>,
    main_gpu_name: Option<&str>,
    wanted: &Wanted,
    os: &str,
) -> CommunityView {
    let model = main_gpu_name.map(gpu_model);
    let your_class = model.as_deref().map(gpu_class);
    let Some(agg) = agg else {
        return CommunityView {
            status: "missing",
            fetching: false,
            generated: None,
            threshold: Threshold::default(),
            your_class,
            matched: None,
            yours: None,
            classes: Vec::new(),
        };
    };
    // Builds of this channel, plus the installed build wherever it is filed.
    let mut builds: BTreeMap<String, &BuildData> = BTreeMap::new();
    if let Some(data) = agg.channels.get(channel) {
        for (build_id, build_data) in &data.builds {
            builds.insert(build_id.clone(), build_data);
        }
    }
    if let Some(build) = build {
        if !builds.contains_key(build) {
            if let Some(build_data) = agg.channels.values().find_map(|p| p.builds.get(build)) {
                builds.insert(build.to_string(), build_data);
            }
        }
    }
    // Per class, per build: the best-fitting bucket.
    let mut classes: BTreeMap<String, Vec<BuildRow>> = BTreeMap::new();
    for (build_id, data) in &builds {
        let mut best: BTreeMap<&str, (u32, &Bucket)> = BTreeMap::new();
        for bucket in &data.buckets {
            let Some(score) = fit(&bucket.cfg, wanted, os) else {
                continue;
            };
            let better = best
                .get(bucket.gpu.as_str())
                .is_none_or(|(s, old)| score > *s || (score == *s && bucket.n > old.n));
            if better {
                best.insert(bucket.gpu.as_str(), (score, bucket));
            }
        }
        for (gpu, (_, bucket)) in best {
            classes.entry(gpu.to_string()).or_default().push(BuildRow {
                build: build_id.clone(),
                version: data.version.clone(),
                yours: Some(build_id.as_str()) == build,
                bucket: bucket.clone(),
            });
        }
    }
    let mut classes: Vec<ClassView> = classes
        .into_iter()
        .map(|(gpu, mut rows)| {
            rows.sort_by(|a, b| b.yours.cmp(&a.yours).then(b.bucket.n.cmp(&a.bucket.n)));
            ClassView { gpu, rows }
        })
        .collect();
    // Most players first, so other classes read from the best-known down.
    classes.sort_by_key(|c| std::cmp::Reverse(c.rows.iter().map(|r| r.bucket.n).sum::<u32>()));
    let tier = model.as_deref().and_then(|m| agg.tiers.get(m));
    let by_model = your_class
        .as_deref()
        .and_then(|class| classes.iter().position(|c| c.gpu == class));
    let by_tier = tier.and_then(|tier| classes.iter().position(|c| &c.gpu == tier));
    // The model's own class once it has numbers; its tier while it has none.
    let has_data = |i: usize| classes[i].rows.iter().any(|r| r.bucket.level != "none");
    let (yours, matched) = match (by_model, by_tier) {
        (Some(model), Some(tier)) if !has_data(model) && has_data(tier) => {
            (Some(tier), Some("tier"))
        }
        (Some(model), _) => (Some(model), Some("model")),
        (None, Some(tier)) => (Some(tier), Some("tier")),
        (None, None) => (None, None),
    };
    CommunityView {
        status: "ready",
        fetching: false,
        generated: agg.generated.clone(),
        threshold: agg.threshold.clone(),
        your_class,
        matched,
        yours,
        classes,
    }
}

/// The aggregate this launcher has: the last one read, kept on disk between runs.
struct Store {
    loaded: bool,
    aggregate: Option<Arc<Aggregate>>,
    etag: Option<String>,
    /// Seconds since 1970 of the last answer (new or unchanged).
    checked: u64,
    fetching: bool,
}

fn store() -> &'static Mutex<Store> {
    static STORE: OnceLock<Mutex<Store>> = OnceLock::new();
    STORE.get_or_init(|| {
        Mutex::new(Store {
            loaded: false,
            aggregate: None,
            etag: None,
            checked: 0,
            fetching: false,
        })
    })
}

#[derive(Default, Serialize, Deserialize)]
struct CacheMeta {
    etag: Option<String>,
    checked: u64,
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

/// The time a request is recorded at, so the next one comes 6 hours after an answer (new or
/// unchanged) and `RETRY` after none (offline, an error, a page that is not the aggregate):
/// not on every snapshot, and not only 6 hours after the launcher started offline.
fn checked_at(answered: bool, now: u64) -> u64 {
    if answered {
        now
    } else {
        now.saturating_sub(REFRESH.as_secs() - RETRY.as_secs())
    }
}

fn parse_aggregate(bytes: &[u8]) -> Option<Aggregate> {
    let agg: Aggregate = serde_json::from_slice(bytes).ok()?;
    (agg.v == VERSION).then_some(agg)
}

/// The aggregate, read from `dir` the first time. When it is older than 6 hours, a newer
/// one is asked for in the background (`If-None-Match`), and `changed` is called when it
/// came. Nothing here blocks the window or fails it: without a network the cached copy,
/// or none, is what there is.
pub(crate) fn aggregate(
    dir: &Path,
    changed: impl Fn() + Send + 'static,
) -> (Option<Arc<Aggregate>>, bool) {
    let mut stored = store().lock().unwrap();
    if !stored.loaded {
        stored.loaded = true;
        if let Ok(bytes) = std::fs::read(dir.join("aggregate.json")) {
            stored.aggregate = parse_aggregate(&bytes).map(Arc::new);
        }
        if let Some(meta) = std::fs::read(dir.join("aggregate.meta.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<CacheMeta>(&b).ok())
        {
            if stored.aggregate.is_some() {
                stored.etag = meta.etag;
            }
            stored.checked = meta.checked;
        }
    }
    let stale = now().saturating_sub(stored.checked) >= REFRESH.as_secs();
    if stale && !stored.fetching {
        stored.fetching = true;
        let etag = stored.etag.clone();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            let result = fetch(etag.as_deref());
            let mut stored = store().lock().unwrap();
            stored.fetching = false;
            let mut came = false;
            let answered = match result {
                Fetched::New(bytes, etag) => match parse_aggregate(&bytes) {
                    Some(agg) => {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(dir.join("aggregate.json"), &bytes);
                        stored.aggregate = Some(Arc::new(agg));
                        stored.etag = etag;
                        came = true;
                        true
                    }
                    None => false,
                },
                Fetched::Same => true,
                Fetched::Failed => false,
            };
            stored.checked = checked_at(answered, now());
            let meta = CacheMeta {
                etag: stored.etag.clone(),
                checked: stored.checked,
            };
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(
                dir.join("aggregate.meta.json"),
                serde_json::to_vec(&meta).unwrap_or_default(),
            );
            drop(stored);
            if came {
                changed();
            }
        });
    }
    (stored.aggregate.clone(), stored.fetching)
}

enum Fetched {
    New(Vec<u8>, Option<String>),
    Same,
    Failed,
}

/// Asks the portal for the aggregate through ureq, which takes the proxy from the environment
/// (proxy.rs). A developer's sign-in also gets the Dev rows.
fn fetch(etag: Option<&str>) -> Fetched {
    let agent = AGGREGATE_HTTP.agent();
    let mut request = agent.get(&aggregate_url());
    if let Some(token) = crate::online::account::token() {
        request = request.set("Authorization", &format!("Bearer {token}"));
    }
    if let Some(etag) = etag {
        request = request.set("If-None-Match", etag);
    }
    match request.call() {
        Ok(response) if response.status() == NOT_MODIFIED => Fetched::Same,
        Ok(response) => {
            let etag = response.header("ETag").map(str::to_string);
            let mut bytes = Vec::new();
            if response
                .into_reader()
                .take(AGGREGATE_LIMIT + 1)
                .read_to_end(&mut bytes)
                .is_err()
                || bytes.len() as u64 > AGGREGATE_LIMIT
            {
                return Fetched::Failed;
            }
            Fetched::New(bytes, etag)
        }
        Err(ureq::Error::Status(NOT_MODIFIED, _)) => Fetched::Same,
        Err(_) => Fetched::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::integrations::system::Gpu;
    use crate::online::feed::Channel;
    use std::path::PathBuf;

    fn fixture_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("bench")
    }

    fn gpu(name: &str, vendor: Vendor, vram: f64) -> Gpu {
        Gpu {
            name: name.into(),
            vendor,
            vram_gb: Some(vram),
        }
    }

    fn session() -> Session {
        Session {
            build: format!(
                "git:{}",
                "3f9c2e1".repeat(6).chars().take(40).collect::<String>()
            ),
            version: Some("0.1.16-beta.2".into()),
            cfg: Cfg {
                rt: Some(false),
                up: Some("dlss-q".into()),
                fg: Some(false),
                preset: Some("balanced".into()),
                scale: Some(0.5),
                ss: Some(true),
                msav: Some("normal".into()),
            },
            fps: Some(Fps {
                n: 1420,
                t0: 121,
                t1: 1544,
                avg: 47.23,
                med: 48.0,
                p5: 31.5,
                p1: 22.04,
                bands: [38, 55, 5, 2, 0, 0],
                iv: Some(1.0),
            }),
            len: 1544,
            exit: "ok".into(),
            mem: Mem {
                ram: Some(11.44),
                vram: Some(7.8),
                vlim: Some(false),
            },
            tel: Tel {
                rv: Some("victory 0.9.3".into()),
                ttff: Some(41.25),
                shp: Some(12.0),
                pmade: Some(120),
                ploaded: Some(1400),
                prej: Some(0),
                prefused: Some(0),
                mguard: Some(1),
                devrm: Some(0),
                dips: Some(3),
            },
            diag: Diag {
                kp: vec!["agility-sdk-old".into()],
                fix: vec![],
                agi: Some("1.716.1".into()),
                sw: 4,
            },
            run: None,
        }
    }

    fn pc(gpus: &[Gpu]) -> Pc {
        let main = crate::integrations::system::main_gpu(gpus);
        Pc {
            os: "windows".into(),
            os_build: Some("10.0.26100".into()),
            gpu: main.map(|g| g.name.clone()),
            vendor: vendor_word(main.map_or(Vendor::Other, |g| g.vendor)).into(),
            vram_gb: main.and_then(|g| g.vram_gb),
            driver: Some("566.36".into()),
            ram_gb: Some(32.0),
            cpu: Some("AMD Ryzen 7 5800X3D 8-Core Processor".into()),
        }
    }

    #[test]
    fn a_payload_meets_the_schema_and_rounds_its_numbers() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0)];
        let sent = payload(&session(), &pc(&gpus), Channel::Release, &[]);
        let value = serde_json::to_value(&sent).unwrap();
        validate(&value).unwrap();
        assert_eq!(sent.gvend, "nvidia");
        assert_eq!(sent.vram, 8);
        assert_eq!(sent.fps.as_ref().unwrap().avg, 47.2);
        assert_eq!(sent.mem.ram, Some(11.4));
        assert_eq!(sent.tel.ttff, Some(41.3));
        // Keys in the contract's order, compact.
        let text = serde_json::to_string(&sent).unwrap();
        assert!(text.starts_with(r#"{"v":2,"lv":""#), "{text}");
        assert!(text.contains(r#""ch":"release","b":"git:"#), "{text}");
        assert!(text.ends_with(r#""sw":4}}"#), "{text}");
    }

    #[test]
    fn private_names_never_reach_the_payload() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060 alice", Vendor::Nvidia, 8.0)];
        let mut played = session();
        played.tel.rv = Some("built in C:\\Users\\alice\\src".into());
        played.diag.kp = vec!["alice".into()];
        let private = vec!["C:\\Users\\alice".to_string(), "alice".to_string()];
        let sent = payload(&played, &pc(&gpus), Channel::Release, &private);
        let text = serde_json::to_string(&sent).unwrap();
        assert!(!text.contains("alice"), "{text}");
        validate(&serde_json::to_value(&sent).unwrap()).unwrap();
    }

    #[test]
    fn out_of_range_measurements_are_kept_within_the_bounds() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0)];
        let mut played = session();
        played.mem.vram = Some(9.9);
        played.mem.ram = Some(200.0);
        played.fps.as_mut().unwrap().bands = [40, 40, 10, 5, 3, 0];
        played.fps.as_mut().unwrap().p5 = 48.04;
        played.diag.kp = (0..30).map(|i| format!("{i}{}", "x".repeat(80))).collect();
        played.exit = "weird".into();
        played.cfg.scale = Some(9.0);
        let sent = payload(&played, &pc(&gpus), Channel::Release, &[]);
        validate(&serde_json::to_value(&sent).unwrap()).unwrap();
        assert_eq!(sent.mem.vram, Some(8.5));
        assert_eq!(sent.mem.ram, Some(40.0));
        assert_eq!(sent.exit, "unknown");
        assert_eq!(sent.diag.kp.len(), 16);
        assert_eq!(sent.cfg.scale, Some(2.0));
        assert_eq!(sent.fps.unwrap().bands.iter().sum::<u32>(), 100);
    }

    #[test]
    fn no_readings_is_null_fps() {
        let gpus = [gpu("AMD Radeon RX 7900 XTX", Vendor::Amd, 24.0)];
        let mut played = session();
        played.fps = None;
        let sent = payload(&played, &pc(&gpus), Channel::Release, &[]);
        assert!(sent.fps.is_none());
        let text = serde_json::to_string(&sent).unwrap();
        assert!(text.contains(r#""fps":null"#));
        validate(&serde_json::to_value(&sent).unwrap()).unwrap();
    }

    #[test]
    fn the_validator_refuses_what_the_schema_refuses() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0)];
        let good =
            serde_json::to_value(payload(&session(), &pc(&gpus), Channel::Release, &[])).unwrap();
        let bad = |edit: &dyn Fn(&mut Value)| {
            let mut value = good.clone();
            edit(&mut value);
            validate(&value).is_err()
        };
        assert!(bad(&|v| v["v"] = 1.into()));
        assert!(bad(&|v| v["extra"] = 1.into()));
        assert!(bad(&|v| v["b"] = "git:abc".into()));
        assert!(bad(&|v| v["ch"] = "Release".into()));
        assert!(bad(&|v| v["bv"] = "0.1 beta".into()));
        assert!(bad(&|v| v["log"] = false.into()));
        assert!(bad(&|v| v["fps"]["p1"] = 60.0.into()));
        assert!(bad(
            &|v| v["fps"]["bands"] = serde_json::json!([50, 10, 0, 0, 0, 0])
        ));
        assert!(bad(&|v| v["fps"]["t1"] = 1.into()));
        assert!(bad(&|v| v["mem"]["vram"] = 12.0.into()));
        assert!(bad(&|v| v["mem"]["ram"] = 41.0.into()));
        assert!(bad(&|v| v["vram"] = 300.into()));
        assert!(bad(&|v| v["exit"] = "boom".into()));
        assert!(bad(&|v| v["os"] = "bsd".into()));
        assert!(bad(&|v| v["tel"]["ttff"] = (-1.0).into()));
        assert!(bad(&|v| v["cfg"]["scale"] = 3.0.into()));
        assert!(bad(&|v| v["fps"] = Value::Null));
        assert!(!bad(&|value| {
            value["fps"] = Value::Null;
            value["tel"]["dips"] = Value::Null;
        }));
        assert!(bad(&|v| v["cfg"]["up"] = "DLSS Q".into()));
        assert!(bad(&|v| v["diag"]["kp"] = serde_json::json!(["a b"])));
        assert!(bad(&|v| v["osb"] = "".into()));
        assert!(bad(&|v| v["run"] = "wine".into()));
        assert!(bad(&|v| v["fps"]["t1"] = 5000.into()));
    }

    #[test]
    fn a_recorded_session_becomes_a_valid_payload() {
        use crate::bench::session_record as r;
        let mut record = r::SessionRecord {
            at: 1_764_460_800,
            b: None,
            os: "windows".into(),
            osb: Some("10.0.26100".into()),
            gpu: Some("NVIDIA GeForce RTX 4070".into()),
            gvend: "nvidia".into(),
            vram: Some(12),
            ram: Some(32),
            cpu: Some("AMD Ryzen 7".into()),
            cfg: r::LaunchCfg {
                up: Some("DLSS-Q".into()),
                ..Default::default()
            },
            fps: Some(r::FpsStats {
                n: 100,
                t0: 121,
                t1: 400,
                avg: 40.0,
                med: 40.0,
                p5: 35.0,
                p1: 30.0,
                bands: vec![0, 100, 0, 0, 0, 0],
                iv: Some(2.0),
            }),
            len: 300,
            exit: r::ExitKind::Crash,
            tel: Some(r::Telemetry {
                ttff: Some(900.0),
                dips: Some(500),
                ..Default::default()
            }),
            diag: Some(r::Diag {
                kp: Some(vec!["needs space".into()]),
                ..Default::default()
            }),
            ..Default::default()
        };
        // No build identity: nothing to share.
        assert!(from_record(&record).is_none());
        record.b = Some(format!("git:{}", "a".repeat(40)));
        let (session, pc) = from_record(&record).unwrap();
        let sent = payload(&session, &pc, Channel::Release, &[]);
        let text = serde_json::to_string(&sent).unwrap();
        validate_text(&text).unwrap();
        assert_eq!(sent.cfg.up.as_deref(), Some("dlss-q"));
        assert_eq!(sent.diag.kp, vec!["needs-space"]);
        assert_eq!(sent.exit, "crash");
        // Readings and the first frame stay within the session.
        assert_eq!(sent.fps.as_ref().unwrap().t1, 301);
        assert_eq!(sent.tel.ttff, None);
        assert_eq!(sent.tel.dips, Some(100));
        assert!(text.contains(r#""drv":null"#), "{text}");
    }

    #[test]
    fn shared_fixtures_agree_with_the_validator() {
        for (folder, ok) in [("valid", true), ("invalid", false)] {
            let dir = fixture_dir().join(folder);
            let mut seen = 0;
            for entry in std::fs::read_dir(&dir).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().and_then(|e| e.to_str()) != Some("json") {
                    continue;
                }
                // The payload text as it would be pasted, bytes and all.
                let text = std::fs::read_to_string(&path).unwrap();
                let result = validate_text(text.trim_end());
                if ok {
                    assert!(result.is_ok(), "{}: {result:?}", path.display());
                } else {
                    // invalid/<code>--<name>.json is refused with <code>.
                    let name = path.file_stem().unwrap().to_string_lossy().into_owned();
                    let code = name.split("--").next().unwrap().to_string();
                    let refusal = result.expect_err(&name);
                    assert_eq!(refusal.code, code, "{name}: {}", refusal.detail);
                }
                seen += 1;
            }
            assert!(seen > 0, "no fixtures in {}", dir.display());
        }
    }

    #[test]
    fn gpu_names_normalise_as_the_shared_fixture_says() {
        let text = std::fs::read_to_string(fixture_dir().join("gpu-normalise.json")).unwrap();
        let cases: BTreeMap<String, String> = serde_json::from_str(&text).unwrap();
        assert!(!cases.is_empty());
        for (input, expected) in cases {
            assert_eq!(gpu_class(&gpu_model(&input)), expected, "{input}");
        }
        // Brackets go in one pass, as lib/gpu.mjs's replacement does (its answers).
        assert_eq!(gpu_model("foo ) (bar) RTX"), "foo ) RTX");
        assert_eq!(
            gpu_model("NVIDIA GeForce RTX 4070 (a (b) c)"),
            "RTX 4070 (a c)"
        );
    }

    #[test]
    fn a_payload_with_several_faults_is_refused_for_the_first_the_action_finds() {
        // The portal walks the schema in its own order (v, lv, ch, …), not by key name.
        let text =
            std::fs::read_to_string(fixture_dir().join("valid/windows-nvidia-full.json")).unwrap();
        let mut value: Value = serde_json::from_str(&text).unwrap();
        value["lv"] = 5.into();
        value["cfg"]["up"] = "DLSS Q".into();
        assert_eq!(validate(&value).unwrap_err().code, "type");
        value["lv"] = "1.0.0".into();
        value["os"] = "bsd".into();
        value["diag"]["kp"] = "x".into();
        assert_eq!(validate(&value).unwrap_err().code, "range");
    }

    #[test]
    fn measurements_past_the_schema_s_limits_still_make_a_valid_payload() {
        let gpus = [gpu("NVIDIA GeForce RTX 5090", Vendor::Nvidia, 999.0)];
        let mut played = session();
        // An uncapped menu: readings above 1000 fps.
        let frames = played.fps.as_mut().unwrap();
        (frames.avg, frames.med, frames.p5, frames.p1, frames.bands) =
            (1480.2, 1500.0, 1300.0, 1210.0, [100, 0, 0, 0, 0, 0]);
        // Readings 25 times a second (iv 0.04) over the window.
        (frames.n, frames.iv) = (35_000, Some(0.04));
        played.mem = Mem {
            ram: Some(5000.0),
            vram: Some(400.0),
            vlim: Some(true),
        };
        played.tel.pmade = Some(u64::from(u32::MAX));
        played.tel.mguard = Some(u64::from(u32::MAX));
        played.tel.devrm = Some(5000);
        played.tel.shp = Some(1e9);
        played.diag.sw = u32::MAX;
        let mut machine = pc(&gpus);
        machine.ram_gb = Some(99_999.0);
        let sent = payload(&played, &machine, Channel::Release, &[]);
        validate_text(&serde_json::to_string(&sent).unwrap()).unwrap();
        let frames = sent.fps.as_ref().unwrap();
        assert_eq!(
            (frames.avg, frames.med, frames.iv),
            (1000.0, 1000.0, Some(0.04))
        );
        assert_eq!((sent.ram, sent.vram), (4096, 256));
        assert_eq!((sent.mem.ram, sent.mem.vram), (Some(4104.0), Some(256.5)));
        assert_eq!(
            (sent.tel.pmade, sent.tel.devrm, sent.tel.shp),
            (Some(10_000_000), Some(1000), None)
        );
        assert_eq!(sent.diag.sw, 1000);
        // A card of 12.4 GB is stated as 12: its peak is checked against 12.5, as the Action does.
        let mut machine = pc(&[gpu("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.4)]);
        machine.ram_gb = Some(16.4);
        let mut played = session();
        played.mem.vram = Some(12.9);
        played.mem.ram = Some(24.4);
        let sent = payload(&played, &machine, Channel::Release, &[]);
        validate_text(&serde_json::to_string(&sent).unwrap()).unwrap();
        assert_eq!((sent.mem.ram, sent.mem.vram), (Some(24.0), Some(12.5)));
    }

    #[test]
    fn a_failed_request_is_asked_again_sooner_than_an_answered_one() {
        let now = 1_764_460_800;
        let due = |checked: u64, at: u64| at.saturating_sub(checked) >= REFRESH.as_secs();
        let answered = checked_at(true, now);
        assert!(!due(answered, now + RETRY.as_secs()));
        assert!(due(answered, now + REFRESH.as_secs()));
        let failed = checked_at(false, now);
        assert!(!due(failed, now + RETRY.as_secs() - 1));
        assert!(due(failed, now + RETRY.as_secs()));
        // A clock near 1970 does not wrap.
        assert_eq!(checked_at(false, 5), 0);
    }

    fn aggregate_fixture() -> Aggregate {
        let text = std::fs::read_to_string(fixture_dir().join("aggregate.json")).unwrap();
        parse_aggregate(text.as_bytes()).unwrap()
    }

    #[test]
    fn the_players_card_finds_its_bucket_then_its_tier() {
        let agg = aggregate_fixture();
        let (project, builds) = agg
            .channels
            .iter()
            .find(|(_, p)| !p.builds.is_empty())
            .map(|(k, p)| (k.clone(), p.builds.keys().cloned().collect::<Vec<_>>()))
            .unwrap();
        let bucket = &agg.channels[&project].builds[&builds[0]].buckets[0];
        let model = bucket.gpu.trim_end_matches(" class").to_string();
        let wanted = Wanted {
            rt: bucket.cfg.rt,
            up: bucket.cfg.up.clone(),
            fg: bucket.cfg.fg,
            run: bucket.cfg.run.clone(),
        };
        let os = bucket.cfg.os.clone().unwrap_or_else(|| "windows".into());
        let view = community(
            Some(&agg),
            &project,
            Some(&builds[0]),
            Some(&model),
            &wanted,
            &os,
        );
        assert_eq!(view.status, "ready");
        let yours = &view.classes[view.yours.expect("a class for this card")];
        assert_eq!(yours.gpu, bucket.gpu);
        assert!(yours.rows[0].yours);
        // A card with no bucket of its own falls back to its tier, when the tier has one.
        if let Some((machine_class, tier)) = agg.tiers.iter().find(|(machine_class, t)| {
            view.classes.iter().any(|c| &c.gpu == *t)
                && !view
                    .classes
                    .iter()
                    .any(|c| c.gpu == gpu_class(machine_class))
        }) {
            let view = community(
                Some(&agg),
                &project,
                None,
                Some(machine_class),
                &wanted,
                &os,
            );
            assert_eq!(view.matched, Some("tier"));
            assert_eq!(&view.classes[view.yours.unwrap()].gpu, tier);
        }
    }

    #[test]
    fn frame_generation_and_other_systems_are_never_mixed_in() {
        let agg: Aggregate = serde_json::from_value(serde_json::json!({
            "v": 2, "generated": "2026-11-30", "threshold": {"early": 2, "accounts": 5, "pcs": 3},
            "tiers": {"RTX 4060": "RTX 4060 / 3070 tier"},
            "channels": {"release": {"builds": {
                "git:aaaa": {"buckets": [
                    {"cfg": {"rt": false, "up": null, "fg": true, "run": null, "os": "windows"}, "gpu": "RTX 4060 class", "n": 9, "pcs": 5, "level": "full",
                     "fps": {"med": 90.0, "iqr": [80.0, 95.0], "p1": 50.0, "n": 9}, "hours": 10.0, "crashes_per_hour": 0.0, "mem": null, "tel": null, "kp": {}},
                    {"cfg": {"rt": false, "up": null, "fg": false, "run": null, "os": "macos"}, "gpu": "RTX 4060 class", "n": 9, "pcs": 5, "level": "full",
                     "fps": null, "hours": 1.0, "crashes_per_hour": 0.0, "mem": null, "tel": null, "kp": {}},
                    {"cfg": {"rt": false, "up": null, "fg": false, "run": null, "os": "windows"}, "gpu": "RTX 4060 class", "n": 1, "pcs": 1, "level": "none",
                     "fps": null, "hours": 1.0, "crashes_per_hour": null, "mem": null, "tel": null, "kp": {}},
                    {"cfg": {"rt": false, "up": null, "fg": false, "run": null, "os": "windows"}, "gpu": "RTX 4060 / 3070 tier", "n": 3, "pcs": 3, "level": "early",
                     "fps": {"med": 40.0, "iqr": [35.0, 44.0], "p1": 20.0, "n": 3}, "hours": 4.0, "crashes_per_hour": 0.25, "mem": null, "tel": null, "kp": {}}
                ]},
                "git:bbbb": {"buckets": [
                    {"cfg": {"rt": false, "up": null, "fg": false, "run": null, "os": "windows"}, "gpu": "RTX 4060 class", "n": 6, "pcs": 4, "level": "early",
                     "fps": {"med": 30.0, "iqr": [25.0, 33.0], "p1": 15.0, "n": 6}, "hours": 8.0, "crashes_per_hour": 0.5, "mem": null, "tel": null, "kp": {}}
                ]}
            }}}
        }))
        .unwrap();
        let wanted = Wanted {
            fg: Some(false),
            rt: Some(false),
            ..Default::default()
        };
        let view = community(
            Some(&agg),
            "release",
            Some("git:aaaa"),
            Some("NVIDIA GeForce RTX 4060"),
            &wanted,
            "windows",
        );
        let class = view
            .classes
            .iter()
            .find(|c| c.gpu == "RTX 4060 class")
            .unwrap();
        // Build aaaa's own-class bucket is the native, Windows one (n 1), not frame generation.
        let mine = class.rows.iter().find(|r| r.build == "git:aaaa").unwrap();
        assert_eq!(mine.bucket.n, 1);
        assert!(mine.yours);
        assert_eq!(class.rows[0].build, "git:aaaa");
        // Two builds for the class: build-vs-build has something to compare.
        assert_eq!(class.rows.len(), 2);
        assert_eq!(view.matched, Some("model"));
        // Without the aggregate: says so, and nothing breaks.
        let none = community(None, "release", None, Some("RTX 4060"), &wanted, "windows");
        assert_eq!(none.status, "missing");
        assert_eq!(none.your_class.as_deref(), Some("RTX 4060 class"));
    }

    #[test]
    fn a_build_promoted_to_another_channel_is_still_found() {
        let agg: Aggregate = serde_json::from_value(serde_json::json!({
            "v": 2, "channels": {"beta": {"builds": {"zip:ff": {"version": "0.1.16-beta.2", "buckets": [
                {"cfg": {"os": "windows"}, "gpu": "RX 7900 XTX class", "n": 2, "pcs": 2, "level": "early"}
            ]}}}}
        }))
        .unwrap();
        let view = community(
            Some(&agg),
            "release",
            Some("zip:ff"),
            Some("AMD Radeon RX 7900 XTX"),
            &Wanted::default(),
            "windows",
        );
        assert_eq!(view.classes.len(), 1);
        assert_eq!(view.yours, Some(0));
        assert!(view.classes[0].rows[0].yours);
        assert_eq!(
            view.classes[0].rows[0].version.as_deref(),
            Some("0.1.16-beta.2")
        );
    }

    #[test]
    fn every_session_is_kept_and_summed_up() {
        use crate::bench::session_record::{ExitKind, FpsStats, MemPeak, SessionRecord};
        let dir = std::env::temp_dir().join(format!("vil-bench-kept-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let session = |at: u64, med: Option<f64>, exit: ExitKind| SessionRecord {
            at,
            len: 600,
            exit,
            fps: med.map(|med| FpsStats {
                med,
                p1: med - 10.0,
                ..Default::default()
            }),
            mem: MemPeak {
                ram: Some(at as f64),
                ..Default::default()
            },
            ..Default::default()
        };
        let keep_one = |key: &str, record, shared| {
            keep(
                &dir,
                &Kept {
                    key: key.into(),
                    record,
                    shared,
                },
            )
            .unwrap()
        };
        keep_one("a", session(1, Some(30.0), ExitKind::Ok), Shared::Sent);
        keep_one("b", session(2, Some(99.0), ExitKind::Ok), Shared::Off);
        keep_one(
            "a",
            session(3, Some(20.0), ExitKind::Crash),
            Shared::Refused("x".into()),
        );
        keep_one("a", session(4, None, ExitKind::Ok), Shared::NotSignedIn);
        // A torn line (a crash mid-write) does not lose the others.
        std::fs::OpenOptions::new()
            .append(true)
            .open(dir.join(HISTORY))
            .and_then(|mut f| std::io::Write::write_all(&mut f, b"{\"key\":\"a\",\n"))
            .unwrap();
        keep_one("a", session(5, Some(26.0), ExitKind::Ok), Shared::Sent);
        let kept_a = kept(&dir, "a");
        assert_eq!(kept_a.len(), 4);
        let mine_view = mine(&kept_a);
        assert_eq!(
            (mine_view.sessions, mine_view.measured, mine_view.played),
            (4, 3, 2400)
        );
        assert_eq!(
            (mine_view.fps_med, mine_view.fps_best, mine_view.fps_worst),
            (Some(26.0), Some(30.0), Some(20.0))
        );
        assert_eq!(mine_view.fps_low, Some(16.0));
        assert_eq!((mine_view.crashes, mine_view.shared), (1, 2));
        assert_eq!(
            (mine_view.first, mine_view.last, mine_view.ram_peak),
            (Some(1), Some(5), Some(5.0))
        );
        assert_eq!(mine(&[]), Mine::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
