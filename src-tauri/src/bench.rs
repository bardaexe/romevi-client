//! The community benchmark (docs/COMMUNITY-BENCHMARK.md): one play session as a
//! "bench-v1" payload the player can share as a GitHub issue, and the published
//! aggregate of everyone's shared sessions, matched to this PC.
//!
//! The launcher sends nothing itself. Sharing opens GitHub's issue form with the
//! payload filled in (and on the clipboard, for when it does not fit the link); the
//! player reads it there and presses Submit. The aggregate is a public file read the
//! way the project list is read, at most every 6 hours, and kept on disk.

use crate::system::Vendor;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The benchmark's own repo: its issue form takes the payload, its Action keeps it.
pub(crate) const BENCH_REPO: &str = "dazacode/vilauncher-bench";
/// The published aggregate, served by GitHub Pages (not raw.githubusercontent.com,
/// whose anonymous limits are low).
pub(crate) const AGGREGATE_URL: &str = "https://dazacode.github.io/vilauncher-bench/aggregate.json";
/// The payload's schema version.
pub(crate) const VERSION: u32 = 1;
/// The aggregate is asked for again at most this often.
const REFRESH: Duration = Duration::from_secs(6 * 3600);
/// After a request that got no aggregate, it is asked for again this much later.
const RETRY: Duration = Duration::from_secs(30 * 60);
/// The largest aggregate read.
const AGGREGATE_LIMIT: u64 = 8_000_000;
/// The same for every player, so one private repo gives one key everywhere; it only
/// keeps the repo's address from being read back from the key.
const PROJECT_SALT: &str = "vilauncher-bench-v1:";
/// The most job-log lines in a saved log.
pub(crate) const LOG_LINES: usize = crate::job_log::MAX_LINES;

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
    pub bands: [u32; 6],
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

/// A "bench-v1" submission. The keys are short so the payload fits an issue link.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Payload {
    pub v: u32,
    pub lv: String,
    pub p: String,
    pub b: String,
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
    pub log: bool,
}

/// One play session, as the launcher recorded it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Session {
    /// "git:" + 40 hex, or "zip:" + 64 hex.
    pub build: String,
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
pub(crate) fn from_record(r: &crate::session_record::SessionRecord) -> Option<(Session, Pc)> {
    use crate::session_record::ExitKind;
    let build = r.b.clone()?;
    let tel = r.tel.clone().unwrap_or_default();
    let diag = r.diag.clone().unwrap_or_default();
    let mut bands = [0u32; 6];
    let fps = r.fps.as_ref().map(|f| {
        for (slot, value) in bands.iter_mut().zip(&f.bands) {
            *slot = *value;
        }
        Fps {
            n: f.n as u64,
            t0: f.t0,
            t1: f.t1,
            avg: f.avg,
            med: f.med,
            p5: f.p5,
            p1: f.p1,
            bands,
            iv: f.iv,
        }
    });
    let session = Session {
        build,
        cfg: Cfg {
            rt: r.cfg.rt,
            up: r.cfg.up.clone(),
            fg: r.cfg.fg,
            preset: r.cfg.preset.clone(),
            scale: r.cfg.scale,
            ss: r.cfg.ss,
            msav: r.cfg.msav.clone(),
        },
        fps,
        len: r.len,
        exit: match r.exit {
            ExitKind::Ok => "ok",
            ExitKind::Crash => "crash",
            ExitKind::Stopped => "stopped",
            ExitKind::Killed => "killed",
            ExitKind::Unknown => "unknown",
        }
        .to_string(),
        mem: Mem {
            ram: r.mem.ram,
            vram: r.mem.vram,
            vlim: r.mem.vlim,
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
        run: r.run.clone(),
    };
    let pc = Pc {
        os: r.os.clone(),
        os_build: r.osb.clone(),
        gpu: r.gpu.clone(),
        vendor: r.gvend.clone(),
        vram_gb: r.vram.map(f64::from),
        driver: r.drv.clone(),
        ram_gb: r.ram.map(f64::from),
        cpu: r.cpu.clone(),
    };
    Some((session, pc))
}

/// The project's key: `owner/name` for a project from the list, else a salted hash of
/// its address ("h:" + 16 hex), so a private or local repo is not named.
pub(crate) fn project_key(repo: &str, listed: bool) -> String {
    let plain = !repo.contains("://")
        && repo.split('/').count() == 2
        && repo
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_' | '.'));
    if listed && plain {
        return repo.to_ascii_lowercase();
    }
    let address = repo
        .trim()
        .trim_end_matches('/')
        .trim_end_matches(".git")
        .to_ascii_lowercase();
    let hash = ring::digest::digest(
        &ring::digest::SHA256,
        format!("{PROJECT_SALT}{address}").as_bytes(),
    );
    let hex: String = hash.as_ref()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("h:{hex}")
}

/// The maker as the payload names it.
pub(crate) fn vendor_word(v: Vendor) -> &'static str {
    match v {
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

fn round1(x: f64) -> f64 {
    if x.is_finite() {
        (x * 10.0).round() / 10.0
    } else {
        0.0
    }
}

/// Bands summing to exactly 100 when they do not already sum to 100 ± 1: each band's share
/// rounded down, and the points left over to the largest remainders.
fn fix_bands(bands: [u32; 6]) -> [u32; 6] {
    let sum: u32 = bands.iter().sum();
    if sum == 0 || (99..=101).contains(&sum) {
        return bands;
    }
    let exact: Vec<f64> = bands
        .iter()
        .map(|b| *b as f64 * 100.0 / sum as f64)
        .collect();
    let mut out = [0u32; 6];
    for (slot, x) in out.iter_mut().zip(&exact) {
        *slot = x.floor() as u32;
    }
    let mut order: Vec<usize> = (0..6).collect();
    order.sort_by(|a, b| {
        (exact[*b] - exact[*b].floor()).total_cmp(&(exact[*a] - exact[*a].floor()))
    });
    let left = 100 - out.iter().sum::<u32>();
    for i in order.into_iter().take(left as usize) {
        out[i] += 1;
    }
    out
}

/// An id as the schema takes it: letters, digits, `.`, `_` and `-`; anything else is `-`.
fn id_text(text: &str) -> String {
    text.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-') {
                c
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
/// through `report::scrub`, so no name or folder in `private` can reach it.
pub(crate) fn payload(
    session: &Session,
    pc: &Pc,
    project: &str,
    log: bool,
    private: &[String],
) -> Payload {
    let clean = |text: &str, max: usize| short(&crate::report::scrub(text, private), max);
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
    let rate = |x: f64| round1(x).clamp(0.0, MAX_FPS);
    let fps = session.fps.as_ref().filter(|f| f.n > 0).map(|f| {
        let (med, p5, p1) = (rate(f.med), rate(f.p5), rate(f.p1));
        // Rounding must keep the lows in order.
        let p5 = p5.min(med);
        Fps {
            n: f.n.min(MAX_COUNT),
            t0: f.t0.min(len + 1).min(MAX_SECONDS),
            // The last reading counted is within the session (a second of slack).
            t1: f.t1.max(f.t0).min(len + 1).min(MAX_SECONDS),
            avg: rate(f.avg),
            med,
            p5,
            p1: p1.min(p5),
            bands: fix_bands(f.bands),
            // Rounded down, so the reading-count check is never tighter than the measurement;
            // under 0.01 s it says nothing.
            iv: f
                .iv
                .filter(|x| x.is_finite() && *x <= 3600.0)
                .map(|x| (x * 100.0).floor() / 100.0)
                .filter(|x| *x > 0.0),
        }
    });
    let gb = |x: Option<f64>, limit: f64| {
        x.filter(|x| x.is_finite() && *x >= 0.0)
            .map(|x| round1(x.min(limit)))
    };
    let count = |x: Option<u64>, max: u64| x.map(|x| x.min(max));
    let seconds = |x: Option<f64>| {
        x.filter(|x| x.is_finite() && *x >= 0.0)
            .map(round1)
            .filter(|x| *x <= MAX_TEL_SECONDS)
    };
    let ids = |list: &[String]| -> Vec<String> {
        list.iter()
            .map(|id| id_text(&clean(id, 64)))
            .filter(|id| !id.is_empty())
            .take(16)
            .collect()
    };
    // Dips are readings: none without readings, at most all of them.
    let dips = match &fps {
        None => session.tel.dips.filter(|d| *d == 0),
        Some(f) => session.tel.dips.map(|d| d.min(f.n)),
    };
    let tel = &session.tel;
    let cfg = &session.cfg;
    Payload {
        v: VERSION,
        lv: short(env!("CARGO_PKG_VERSION"), 32),
        p: project.to_string(),
        b: session.build.clone(),
        os: match pc.os.as_str() {
            os @ ("windows" | "macos" | "linux") => os.to_string(),
            _ => "linux".to_string(),
        },
        osb: clean_opt(&pc.os_build, 32),
        // A runner only on a Mac.
        run: session.run.clone().filter(|r| {
            pc.os == "macos" && matches!(r.as_str(), "crossover" | "wine" | "d3dmetal")
        }),
        gpu: pc
            .gpu
            .as_deref()
            .map(|g| clean(g, 96))
            .filter(|g| !g.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        gvend: match pc.vendor.as_str() {
            v @ ("nvidia" | "amd" | "intel" | "apple") => v.to_string(),
            _ => "other".to_string(),
        },
        drv: clean_opt(&pc.driver, 32),
        vram: vram_total as u32,
        ram: ram_total as u32,
        cpu: pc
            .cpu
            .as_deref()
            .map(|c| clean(c, 96))
            .filter(|c| !c.is_empty())
            .unwrap_or_else(|| "unknown".to_string()),
        cfg: Cfg {
            rt: cfg.rt,
            up: clean_opt(&cfg.up, 32)
                .map(|up| upscaler_text(&up))
                .filter(|up| !up.is_empty()),
            fg: cfg.fg,
            preset: clean_opt(&cfg.preset, 32),
            scale: cfg
                .scale
                .filter(|s| s.is_finite())
                .map(|s| (s.clamp(0.25, 2.0) * 100.0).round() / 100.0),
            ss: cfg.ss,
            msav: clean_opt(&cfg.msav, 16),
        },
        fps,
        len,
        exit: match session.exit.as_str() {
            e @ ("ok" | "crash" | "stopped" | "killed") => e.to_string(),
            _ => "unknown".to_string(),
        },
        mem: Mem {
            ram: gb(session.mem.ram, ram_total + 8.0),
            vram: gb(session.mem.vram, vram_total + 0.5),
            vlim: session.mem.vlim,
        },
        tel: Tel {
            rv: clean_opt(&tel.rv, 64),
            // A first frame after the session ended is a misreading: not known.
            ttff: seconds(tel.ttff).filter(|x| *x <= (len + 1) as f64),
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
            agi: clean_opt(&session.diag.agi, 32),
            sw: session.diag.sw.min(MAX_SWITCHES),
        },
        log,
    }
}

// --- Checking a payload (the schema's rules, as the benchmark's Action checks them) --

/// The schema, as the benchmark repo publishes it (`bench/bench-v1.schema.json` is a copy).
const SCHEMA: &str = include_str!("../bench/bench-v1.schema.json");
/// The largest payload text the Action takes, in UTF-8 bytes.
pub(crate) const MAX_BYTES: usize = 8192;
/// The lowest and highest frame rate of each band, in play_stats.rs BANDS order.
const BAND_FLOORS: [f64; 6] = [60.0, 30.0, 20.0, 10.0, 5.0, 0.0];
const BAND_CEILINGS: [f64; 6] = [1000.0, 60.0, 30.0, 20.0, 10.0, 5.0];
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

/// Why the Action would refuse a payload: its code (as in the shared fixtures' names,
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
    if let Some(re) = cache.get(source) {
        return Some(re.clone());
    }
    let re = regex::Regex::new(source).ok()?;
    cache.insert(source.to_string(), re.clone());
    Some(re)
}

fn type_matches(value: &Value, ty: &str) -> bool {
    match ty {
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
    if let Some(ty) = schema.get("type") {
        let types: Vec<&str> = match ty {
            Value::String(t) => vec![t.as_str()],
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
        Value::Number(n) => {
            let x = n.as_f64().unwrap_or(f64::NAN);
            if !x.is_finite() {
                return refuse("range", format!("{at} must be finite"));
            }
            if num("minimum").is_some_and(|m| x < m)
                || num("exclusiveMinimum").is_some_and(|m| x <= m)
                || num("maximum").is_some_and(|m| x > m)
            {
                return refuse("range", format!("{at} is out of range"));
            }
        }
        Value::String(s) => {
            let length = s.chars().count() as f64;
            if num("minLength").is_some_and(|m| length < m) {
                return refuse("range", format!("{at} is too short"));
            }
            if num("maxLength").is_some_and(|m| length > m) {
                return refuse("range", format!("{at} is too long"));
            }
            if let Some(source) = schema.get("pattern").and_then(Value::as_str) {
                if !pattern(source).is_some_and(|re| re.is_match(s)) {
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
                for (i, v) in items.iter().enumerate() {
                    walk(item, v, &format!("{path}[{i}]"))?;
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
                    format!("{at} has a field that bench-v1 does not define"),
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
                if let Some(v) = map.get(key) {
                    let inner = if path.is_empty() {
                        key.to_string()
                    } else {
                        format!("{path}.{key}")
                    };
                    walk(sub, v, &inner)?;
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
    let lo: Vec<f64> = bands.iter().map(|r| ((r - 1.0) / 100.0).max(0.0)).collect();
    let hi: Vec<f64> = bands.iter().map(|r| ((r + 1.0) / 100.0).min(1.0)).collect();
    let extreme = |values: &[f64; 6], order: [usize; 6]| {
        let mut share = lo.clone();
        let mut left = 1.0 - share.iter().sum::<f64>();
        for i in order {
            let add = (hi[i] - share[i]).min(left.max(0.0));
            share[i] += add;
            left -= add;
        }
        share.iter().zip(values).map(|(s, v)| s * v).sum::<f64>()
    };
    (
        extreme(&BAND_FLOORS, [5, 4, 3, 2, 1, 0]),
        extreme(&BAND_CEILINGS, [0, 1, 2, 3, 4, 5]),
    )
}

/// Whether the benchmark's Action would accept `v` as "bench-v1": the schema, then the rules
/// across fields, in its order, stopping at the first refusal.
pub(crate) fn validate(v: &Value) -> Result<(), Refusal> {
    if !v.is_object() {
        return refuse("not-object", "payload is not a JSON object");
    }
    if v.get("v").is_none() {
        return refuse("missing-field", "v is missing");
    }
    if v["v"] != 1 {
        return refuse("version", "v must be 1");
    }
    walk(schema(), v, "")?;
    let f = |k: &str| v["fps"][k].as_f64().unwrap_or(0.0);
    let len = v["len"].as_f64().unwrap_or(0.0);
    if v["fps"].is_object() {
        if f("p1") > f("p5") || f("p5") > f("med") {
            return refuse("lows-order", "fps.p1 <= fps.p5 <= fps.med does not hold");
        }
        let bands: Vec<f64> = v["fps"]["bands"]
            .as_array()
            .map(|b| b.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        let sum: f64 = bands.iter().sum();
        if !(99.0..=101.0).contains(&sum) {
            return refuse("bands-sum", format!("fps.bands sum to {sum}"));
        }
        let (min, max) = avg_bounds(&bands);
        if f("avg") < min - ROUNDING
            || f("avg") > max + ROUNDING
            || f("avg") < f("p1") * 0.99 - ROUNDING
        {
            return refuse("avg-bounds", "fps.avg is outside what the bands allow");
        }
        if f("t1") < f("t0") || f("t1") > len + 1.0 {
            return refuse("reading-window", "fps.t0 / fps.t1 do not fit the session");
        }
        if let Some(iv) = v["fps"]["iv"].as_f64() {
            if f("n") > 2.0 * (f("t1") - f("t0") + 1.0) / iv + 2.0 {
                return refuse("reading-count", "fps.n is too high for the reading window");
            }
        }
    }
    if v["mem"]["ram"]
        .as_f64()
        .is_some_and(|r| r > v["ram"].as_f64().unwrap_or(0.0) + 8.0)
    {
        return refuse("mem-ram", "mem.ram is above ram + 8 GB");
    }
    if v["mem"]["vram"]
        .as_f64()
        .is_some_and(|r| r > v["vram"].as_f64().unwrap_or(0.0) + 0.5)
    {
        return refuse("mem-vram", "mem.vram is above vram + 0.5 GB");
    }
    if let Some(dips) = v["tel"]["dips"].as_f64() {
        if (!v["fps"].is_object() && dips > 0.0) || (v["fps"].is_object() && dips > f("n")) {
            return refuse("tel-counts", "tel.dips does not fit the readings");
        }
    }
    if v["tel"]["ttff"].as_f64().is_some_and(|t| t > len + 1.0) {
        return refuse("tel-counts", "tel.ttff is after the end of the session");
    }
    if !v["run"].is_null() && v["os"] != "macos" {
        return refuse("runner-os", "run is set but os is not macos");
    }
    Ok(())
}

/// The same for payload text, as pasted into the issue.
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

// --- The issue link -----------------------------------------------------------------

/// What the share dialog shows and opens.
#[derive(Serialize)]
pub(crate) struct Share {
    pub title: String,
    /// The payload on one line: what goes on the clipboard and in the link.
    pub payload: String,
    /// The same, indented, for reading.
    pub pretty: String,
    pub url: String,
    /// Whether the link carries the payload; false: the form asks for the clipboard's.
    pub in_link: bool,
    /// Whether this session's log can be saved to attach ([`log_ready`]); set by the caller.
    pub log_ready: bool,
}

fn issue_link(title: &str, payload: Option<&str>) -> String {
    let mut url = url::Url::parse(&format!("https://github.com/{BENCH_REPO}/issues/new"))
        .expect("a fixed address");
    {
        let mut query = url.query_pairs_mut();
        query
            .append_pair("template", "bench.yml")
            .append_pair("title", title);
        if let Some(payload) = payload {
            query.append_pair("payload", payload);
        }
    }
    url.into()
}

/// The issue for `payload`: within `report::LINK_LIMIT`, else without the payload, which
/// the window puts on the clipboard before it opens the link.
pub(crate) fn share(payload: &Payload) -> Share {
    let compact = serde_json::to_string(payload).unwrap_or_default();
    let build = payload
        .b
        .split_once(':')
        .map_or(payload.b.as_str(), |(_, h)| h);
    let title = format!(
        "Benchmark: {} {}",
        payload.p,
        build.chars().take(7).collect::<String>()
    );
    let full = issue_link(&title, Some(&compact));
    let (url, in_link) = if full.len() <= crate::report::LINK_LIMIT {
        (full, true)
    } else {
        (issue_link(&title, None), false)
    };
    Share {
        title,
        pretty: serde_json::to_string_pretty(payload).unwrap_or_default(),
        payload: compact,
        url,
        in_link,
        log_ready: false,
    }
}

/// Whether the project's saved Play log is the session that started at `at`: each Play
/// records one session and overwrites the Play log, so only the newest session (`newest_at`)
/// has its log, and only when that log was written after the session started.
pub(crate) fn log_ready(workspace: &Path, slug: &str, at: u64, newest_at: Option<u64>) -> bool {
    newest_at == Some(at)
        && crate::job_log::read_play_tail(workspace, slug, 1)
            .is_some_and(|(written, lines)| written >= at && !lines.is_empty())
}

/// Saves the last `LOG_LINES` lines of the session's Play log, without colour codes and
/// through `report::scrub`, as a file the player can drag into the issue. Returns its path.
/// Refused unless the log is that session's ([`log_ready`]).
pub(crate) fn save_log(
    workspace: &Path,
    slug: &str,
    at: u64,
    newest_at: Option<u64>,
    private: &[String],
) -> Result<PathBuf, String> {
    if !log_ready(workspace, slug, at, newest_at) {
        return Err(msg_str!(
            "Only the latest session's log is kept, so this session's log can't be saved."
        )
        .to_string());
    }
    let (_, lines) = crate::job_log::read_play_tail(workspace, slug, LOG_LINES)
        .filter(|(_, lines)| !lines.is_empty())
        .ok_or_else(|| msg_str!("There is no log for this project yet.").to_string())?;
    let text: String = lines
        .iter()
        .map(|line| {
            scrub_identifiers(&crate::report::scrub(&crate::report::plain(line), private)) + "\n"
        })
        .collect();
    let dir = workspace.join("logs").join("share");
    std::fs::create_dir_all(&dir).map_err(|error| msg!("Could not save the log: {error}"))?;
    let name: String = slug
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let path = dir.join(format!("{name}-session.log"));
    std::fs::write(&path, text).map_err(|error| msg!("Could not save the log: {error}"))?;
    Ok(path)
}

/// The identifiers the benchmark's log scan refuses (its lib/scan.mjs): a user name in a home
/// folder or a `USER=` line, email, MAC and public IP addresses, GUIDs and serial-like values.
/// Each is replaced by `<user>` or `<private>`, which the scan allows.
pub(crate) fn scrub_identifiers(line: &str) -> String {
    use regex::{Captures, Regex};
    struct Patterns {
        home: Regex,
        user_key: Regex,
        user_env: Regex,
        email: Regex,
        mac: Regex,
        ipv4: Regex,
        ipv6: Regex,
        guid: Regex,
        serial: Regex,
    }
    static PATTERNS: OnceLock<Patterns> = OnceLock::new();
    let p = PATTERNS.get_or_init(|| Patterns {
        home: Regex::new(r#"(?i)((?:[A-Za-z]:)?[\\/]+(?:Users|home|Documents and Settings)[\\/]+)([^\\/\r\n"'`\t]+)"#).unwrap(),
        user_key: Regex::new(r"(?i)\b((?:user[ _-]?name|login[ _-]?name|logname)\s*[:=]\s*)([^<\[%$*~\s]\S*)").unwrap(),
        user_env: Regex::new(r"\b(USER=)([^<\[%$*~\s]\S*)").unwrap(),
        email: Regex::new(r"([A-Za-z0-9._%+-]+)@[A-Za-z0-9-]+(?:\.[A-Za-z0-9-]+)*\.[A-Za-z]{2,}\b").unwrap(),
        mac: Regex::new(r"\b[0-9A-Fa-f]{2}([:-])[0-9A-Fa-f]{2}(?:[:-][0-9A-Fa-f]{2}){4}\b").unwrap(),
        ipv4: Regex::new(r"(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})").unwrap(),
        ipv6: Regex::new(r"[0-9A-Fa-f]{0,4}(?::[0-9A-Fa-f]{0,4}){2,7}").unwrap(),
        guid: Regex::new(r"\b[0-9A-Fa-f]{8}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{4}-[0-9A-Fa-f]{12}\b").unwrap(),
        serial: Regex::new(r"(?i)\b((?:serial(?:[ _-]?(?:number|no))?|s/n|hwid|hardware[ _-]?id|machine[ _-]?id|uuid)\s*[:=#]\s*)([A-Za-z0-9_.-]{6,})").unwrap(),
    });
    // What the scan takes as a stand-in, not a name.
    let placeholder = |name: &str| {
        let lower = name.trim().to_ascii_lowercase();
        name.starts_with('<')
            || name.starts_with('[')
            || name.starts_with('%')
            || name.starts_with('$')
            || name.starts_with('~')
            || name.starts_with('*')
            || matches!(
                lower.as_str(),
                "public" | "default" | "default user" | "all users" | "shared"
            )
    };
    let mut out = p
        .home
        .replace_all(line, |c: &Captures| {
            if placeholder(&c[2]) {
                c[0].to_string()
            } else {
                format!("{}<user>", &c[1])
            }
        })
        .into_owned();
    out = p.user_key.replace_all(&out, "${1}<user>").into_owned();
    out = p.user_env.replace_all(&out, "${1}<user>").into_owned();
    out = p
        .email
        .replace_all(&out, |c: &Captures| {
            if c[1].eq_ignore_ascii_case("git") {
                c[0].to_string()
            } else {
                "<private>".to_string()
            }
        })
        .into_owned();
    out = p
        .mac
        .replace_all(&out, |c: &Captures| {
            let hex: String = c[0].chars().filter(|ch| ch.is_ascii_hexdigit()).collect();
            if hex.chars().all(|ch| ch == '0') || hex.eq_ignore_ascii_case("ffffffffffff") {
                c[0].to_string()
            } else {
                "<private>".to_string()
            }
        })
        .into_owned();
    out = replace_checked(&out, &p.ipv4, |text, start, end, c| {
        let before = text[..start].chars().last();
        let after = text[end..].chars().next();
        let after2 = text[end..].chars().nth(1);
        if before.is_some_and(|b| b.is_alphanumeric() || b == '_' || b == '.')
            || after.is_some_and(|a| a.is_alphanumeric() || a == '_')
            || (after == Some('.') && after2.is_some_and(|d| d.is_ascii_digit()))
        {
            return false;
        }
        let octets: Vec<u32> = (1..=4).map(|i| c[i].parse().unwrap_or(999)).collect();
        let (a, b) = (octets[0], octets[1]);
        if octets.iter().any(|o| *o > 255)
            || a == 0
            || a == 10
            || a == 127
            || a >= 224
            || (a == 169 && b == 254)
            || (a == 172 && (16..=31).contains(&b))
            || (a == 192 && b == 168)
            || (a == 100 && (64..=127).contains(&b))
        {
            return false;
        }
        // "version 1.2.3.4", "driver 31.0.15.5" are versions.
        let head: String = text[..start]
            .chars()
            .rev()
            .take(12)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let head = head
            .trim_end()
            .trim_end_matches([':', '='])
            .trim_end()
            .to_ascii_lowercase();
        !["version", "ver", "ver.", "build", "driver", "v"]
            .iter()
            .any(|w| head.ends_with(w))
    });
    out = replace_checked(&out, &p.ipv6, |text, start, end, c| {
        let candidate = &c[0];
        let before = text[..start].chars().last();
        let after = text[end..].chars().next();
        if before.is_some_and(|b| b.is_alphanumeric() || b == '_' || b == ':')
            || after.is_some_and(|a| a.is_alphanumeric() || a == '_' || a == ':')
        {
            return false;
        }
        let groups: Vec<&str> = candidate.split(':').collect();
        let empty = groups.iter().filter(|g| g.is_empty()).count();
        let full = groups.len() == 8 && empty == 0;
        // The scan's short form: groups, then "::", then groups (or nothing).
        let short = candidate.contains("::")
            && candidate.matches("::").count() == 1
            && !candidate.starts_with("::")
            && groups.len() <= 9;
        let lower = candidate.to_ascii_lowercase();
        let zero = lower.split(':').all(|g| g.chars().all(|ch| ch == '0'));
        (full || short) && lower != "::" && lower != "::1" && !zero
    });
    out = p
        .guid
        .replace_all(&out, |c: &Captures| {
            if c[0].chars().all(|ch| ch == '0' || ch == '-') {
                c[0].to_string()
            } else {
                "<private>".to_string()
            }
        })
        .into_owned();
    p.serial
        .replace_all(&out, |c: &Captures| {
            let value = &c[2];
            let small_hex = value.len() <= 10
                && value.to_ascii_lowercase().starts_with("0x")
                && value[2..].chars().all(|ch| ch.is_ascii_hexdigit());
            if placeholder(value) || small_hex {
                c[0].to_string()
            } else {
                format!("{}<private>", &c[1])
            }
        })
        .into_owned()
}

/// `re`'s matches in `text` replaced by `<private>` where `keep` says so (a stand-in for the
/// look-arounds the regex crate does not have).
fn replace_checked(
    text: &str,
    re: &regex::Regex,
    replace: impl Fn(&str, usize, usize, &regex::Captures) -> bool,
) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last = 0;
    for c in re.captures_iter(text) {
        let m = c.get(0).unwrap();
        if m.as_str().is_empty() || !replace(text, m.start(), m.end(), &c) {
            continue;
        }
        out.push_str(&text[last..m.start()]);
        out.push_str("<private>");
        last = m.end();
    }
    out.push_str(&text[last..]);
    out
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
    pub projects: BTreeMap<String, ProjectData>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
pub(crate) struct Threshold {
    pub early: u32,
    pub accounts: u32,
    pub pcs: u32,
}

impl Default for Threshold {
    fn default() -> Self {
        Self {
            early: 2,
            accounts: 5,
            pcs: 3,
        }
    }
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct ProjectData {
    #[serde(default)]
    pub builds: BTreeMap<String, BuildData>,
}

#[derive(Clone, Debug, Default, Deserialize)]
pub(crate) struct BuildData {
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
        let memory = lower.len() > 2
            && lower.ends_with("gb")
            && lower[..lower.len() - 2].bytes().all(|b| b.is_ascii_digit());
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
        score += 2;
    }
    if wanted.up.is_some() && bucket.up == wanted.up {
        score += 1;
    }
    Some(score)
}

/// One build's numbers for one GPU class.
#[derive(Clone, Debug, Serialize)]
pub(crate) struct BuildRow {
    /// "git:…" or "zip:…".
    pub build: String,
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

/// What "Players with a card like yours" shows for one project.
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

/// The project's buckets, by GPU class, for the player's configuration. `project` is the
/// payload key; `build` the installed build ("git:…"/"zip:…"), also found under another
/// key (an imported ZIP or a fork on the same commit).
pub(crate) fn community(
    agg: Option<&Aggregate>,
    project: &str,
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
    // Builds of this project, plus the installed build wherever it is filed.
    let mut builds: BTreeMap<String, &BuildData> = BTreeMap::new();
    if let Some(data) = agg.projects.get(project) {
        for (b, d) in &data.builds {
            builds.insert(b.clone(), d);
        }
    }
    if let Some(build) = build {
        if !builds.contains_key(build) {
            if let Some(d) = agg.projects.values().find_map(|p| p.builds.get(build)) {
                builds.insert(build.to_string(), d);
            }
        }
    }
    // Per class, per build: the best-fitting bucket.
    let mut classes: BTreeMap<String, Vec<BuildRow>> = BTreeMap::new();
    for (b, data) in &builds {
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
                build: b.clone(),
                yours: Some(b.as_str()) == build,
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
        (Some(m), Some(t)) if !has_data(m) && has_data(t) => (Some(t), Some("tier")),
        (Some(m), _) => (Some(m), Some("model")),
        (None, Some(t)) => (Some(t), Some("tier")),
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
    (agg.v == 1).then_some(agg)
}

/// The aggregate, read from `dir` the first time. When it is older than 6 hours, a newer
/// one is asked for in the background (`If-None-Match`), and `changed` is called when it
/// came. Nothing here blocks the window or fails it: without a network the cached copy,
/// or none, is what there is.
pub(crate) fn aggregate(
    dir: &Path,
    changed: impl Fn() + Send + 'static,
) -> (Option<Arc<Aggregate>>, bool) {
    let mut s = store().lock().unwrap();
    if !s.loaded {
        s.loaded = true;
        if let Ok(bytes) = std::fs::read(dir.join("aggregate.json")) {
            s.aggregate = parse_aggregate(&bytes).map(Arc::new);
        }
        if let Some(meta) = std::fs::read(dir.join("aggregate.meta.json"))
            .ok()
            .and_then(|b| serde_json::from_slice::<CacheMeta>(&b).ok())
        {
            if s.aggregate.is_some() {
                s.etag = meta.etag;
            }
            s.checked = meta.checked;
        }
    }
    let stale = now().saturating_sub(s.checked) >= REFRESH.as_secs();
    if stale && !s.fetching {
        s.fetching = true;
        let etag = s.etag.clone();
        let dir = dir.to_path_buf();
        std::thread::spawn(move || {
            let result = fetch(etag.as_deref());
            let mut s = store().lock().unwrap();
            s.fetching = false;
            let mut came = false;
            let answered = match result {
                Fetched::New(bytes, etag) => match parse_aggregate(&bytes) {
                    Some(agg) => {
                        let _ = std::fs::create_dir_all(&dir);
                        let _ = std::fs::write(dir.join("aggregate.json"), &bytes);
                        s.aggregate = Some(Arc::new(agg));
                        s.etag = etag;
                        came = true;
                        true
                    }
                    None => false,
                },
                Fetched::Same => true,
                Fetched::Failed => false,
            };
            s.checked = checked_at(answered, now());
            let meta = CacheMeta {
                etag: s.etag.clone(),
                checked: s.checked,
            };
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(
                dir.join("aggregate.meta.json"),
                serde_json::to_vec(&meta).unwrap_or_default(),
            );
            drop(s);
            if came {
                changed();
            }
        });
    }
    (s.aggregate.clone(), s.fetching)
}

enum Fetched {
    New(Vec<u8>, Option<String>),
    Same,
    Failed,
}

/// Asks for the aggregate through ureq, which takes the proxy from the environment
/// (proxy.rs), like the project list.
fn fetch(etag: Option<&str>) -> Fetched {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(20))
        .user_agent(crate::brand::USER_AGENT)
        .build();
    let mut request = agent.get(AGGREGATE_URL);
    if let Some(etag) = etag {
        request = request.set("If-None-Match", etag);
    }
    match request.call() {
        Ok(response) if response.status() == 304 => Fetched::Same,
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
        Err(ureq::Error::Status(304, _)) => Fetched::Same,
        Err(_) => Fetched::Failed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Gpu;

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
        let main = crate::system::main_gpu(gpus);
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
        let p = payload(&session(), &pc(&gpus), "owner/repo", false, &[]);
        let value = serde_json::to_value(&p).unwrap();
        validate(&value).unwrap();
        assert_eq!(p.gvend, "nvidia");
        assert_eq!(p.vram, 8);
        assert_eq!(p.fps.as_ref().unwrap().avg, 47.2);
        assert_eq!(p.mem.ram, Some(11.4));
        assert_eq!(p.tel.ttff, Some(41.3));
        // Keys in the contract's order, compact.
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.starts_with(r#"{"v":1,"lv":""#), "{text}");
        assert!(text.ends_with(r#","log":false}"#), "{text}");
    }

    #[test]
    fn private_names_never_reach_the_payload() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060 alice", Vendor::Nvidia, 8.0)];
        let mut s = session();
        s.tel.rv = Some("built in C:\\Users\\alice\\src".into());
        s.diag.kp = vec!["alice".into()];
        let private = vec!["C:\\Users\\alice".to_string(), "alice".to_string()];
        let p = payload(&s, &pc(&gpus), "owner/repo", false, &private);
        let text = serde_json::to_string(&p).unwrap();
        assert!(!text.contains("alice"), "{text}");
        validate(&serde_json::to_value(&p).unwrap()).unwrap();
    }

    #[test]
    fn out_of_range_measurements_are_kept_within_the_bounds() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0)];
        let mut s = session();
        s.mem.vram = Some(9.9);
        s.mem.ram = Some(200.0);
        s.fps.as_mut().unwrap().bands = [40, 40, 10, 5, 3, 0];
        s.fps.as_mut().unwrap().p5 = 48.04;
        s.diag.kp = (0..30).map(|i| format!("{i}{}", "x".repeat(80))).collect();
        s.exit = "weird".into();
        s.cfg.scale = Some(9.0);
        let p = payload(&s, &pc(&gpus), "owner/repo", true, &[]);
        validate(&serde_json::to_value(&p).unwrap()).unwrap();
        assert_eq!(p.mem.vram, Some(8.5));
        assert_eq!(p.mem.ram, Some(40.0));
        assert_eq!(p.exit, "unknown");
        assert_eq!(p.diag.kp.len(), 16);
        assert_eq!(p.cfg.scale, Some(2.0));
        assert_eq!(p.fps.unwrap().bands.iter().sum::<u32>(), 100);
    }

    #[test]
    fn no_readings_is_null_fps() {
        let gpus = [gpu("AMD Radeon RX 7900 XTX", Vendor::Amd, 24.0)];
        let mut s = session();
        s.fps = None;
        let p = payload(&s, &pc(&gpus), "owner/repo", false, &[]);
        assert!(p.fps.is_none());
        let text = serde_json::to_string(&p).unwrap();
        assert!(text.contains(r#""fps":null"#));
        validate(&serde_json::to_value(&p).unwrap()).unwrap();
    }

    #[test]
    fn listed_repos_are_named_and_others_hashed_the_same_for_everyone() {
        assert_eq!(project_key("Owner/Repo", true), "owner/repo");
        let a = project_key("https://git.example.com/me/secret.git", false);
        let b = project_key("https://git.example.com/me/secret/", false);
        assert_eq!(a, b);
        assert!(a.starts_with("h:") && a.len() == 18, "{a}");
        assert!(!a.contains("secret"));
        // An added GitHub repo that is not in the list is hashed too.
        assert!(project_key("me/private-fork", false).starts_with("h:"));
        let v = serde_json::to_value(payload(
            &session(),
            &pc(&[gpu("RTX", Vendor::Nvidia, 8.0)]),
            &a,
            false,
            &[],
        ))
        .unwrap();
        validate(&v).unwrap();
    }

    #[test]
    fn a_typical_payload_fits_the_link() {
        // Long names everywhere a real PC has them: the payload stays in the link.
        let gpus = [gpu(
            "NVIDIA GeForce RTX 4090 Laptop GPU with a long vendor suffix name",
            Vendor::Nvidia,
            16.0,
        )];
        let mut s = session();
        s.diag.kp = (0..4)
            .map(|i| format!("known-problem-number-{i}"))
            .collect();
        s.diag.fix = (0..2).map(|i| format!("fix-number-{i}")).collect();
        let mut machine = pc(&gpus);
        machine.cpu =
            Some("Intel(R) Core(TM) i9-14900HX 24-Core Processor with extra words in it".into());
        let p = payload(
            &s,
            &machine,
            &format!("{}/{}", "o".repeat(39), "n".repeat(100)),
            true,
            &[],
        );
        let share = share(&p);
        assert!(share.in_link, "{} chars", share.url.len());
        assert!(share.url.len() <= crate::report::LINK_LIMIT);
        let link = url::Url::parse(&share.url).unwrap();
        let sent = link
            .query_pairs()
            .find(|(k, _)| k == "payload")
            .unwrap()
            .1
            .into_owned();
        assert_eq!(sent, share.payload);
        assert!(share.title.starts_with("Benchmark: ooo"));
    }

    #[test]
    fn the_worst_case_payload_falls_back_to_the_clipboard_within_the_limit() {
        let gpus = [gpu(&"G".repeat(200), Vendor::Other, 256.0)];
        let mut s = session();
        s.diag.kp = (0..16)
            .map(|i| format!("{i:02}{}", "k".repeat(62)))
            .collect();
        s.diag.fix = (0..16)
            .map(|i| format!("{i:02}{}", "f".repeat(62)))
            .collect();
        s.tel.rv = Some("r".repeat(64));
        s.diag.agi = Some("a".repeat(32));
        s.cfg.preset = Some("p\"&?#".repeat(10));
        let mut machine = pc(&gpus);
        machine.cpu = Some("\u{00e9}".repeat(96));
        machine.ram_gb = Some(4096.0);
        let project = format!("{}/{}", "o".repeat(39), "n".repeat(100));
        let p = payload(&s, &machine, &project, true, &[]);
        validate(&serde_json::to_value(&p).unwrap()).unwrap();
        let share = share(&p);
        assert!(!share.in_link);
        assert!(
            share.url.len() <= crate::report::LINK_LIMIT,
            "{}",
            share.url.len()
        );
        assert!(!share.url.contains("payload="));
        assert!(share.url.contains("template=bench.yml"));
        // The clipboard text is the whole payload, on one line.
        assert!(!share.payload.contains('\n'));
        assert!(share.pretty.contains('\n'));
        assert_eq!(serde_json::from_str::<Payload>(&share.payload).unwrap(), p);
    }

    #[test]
    fn the_validator_refuses_what_the_schema_refuses() {
        let gpus = [gpu("NVIDIA GeForce RTX 4060", Vendor::Nvidia, 8.0)];
        let good = serde_json::to_value(payload(&session(), &pc(&gpus), "owner/repo", false, &[]))
            .unwrap();
        let bad = |edit: &dyn Fn(&mut Value)| {
            let mut v = good.clone();
            edit(&mut v);
            validate(&v).is_err()
        };
        assert!(bad(&|v| v["v"] = 2.into()));
        assert!(bad(&|v| v["extra"] = 1.into()));
        assert!(bad(&|v| v["b"] = "git:abc".into()));
        assert!(bad(&|v| v["p"] = "Owner/Repo".into()));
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
        assert!(!bad(&|v| {
            v["fps"] = Value::Null;
            v["tel"]["dips"] = Value::Null;
        }));
        assert!(bad(&|v| v["cfg"]["up"] = "DLSS Q".into()));
        assert!(bad(&|v| v["diag"]["kp"] = serde_json::json!(["a b"])));
        assert!(bad(&|v| v["osb"] = "".into()));
        assert!(bad(&|v| v["run"] = "wine".into()));
        assert!(bad(&|v| v["fps"]["t1"] = 5000.into()));
    }

    #[test]
    fn a_recorded_session_becomes_a_valid_payload() {
        use crate::session_record as r;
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
        let p = payload(&session, &pc, "owner/repo", false, &[]);
        let text = serde_json::to_string(&p).unwrap();
        validate_text(&text).unwrap();
        assert_eq!(p.cfg.up.as_deref(), Some("dlss-q"));
        assert_eq!(p.diag.kp, vec!["needs-space"]);
        assert_eq!(p.exit, "crash");
        // Readings and the first frame stay within the session.
        assert_eq!(p.fps.as_ref().unwrap().t1, 301);
        assert_eq!(p.tel.ttff, None);
        assert_eq!(p.tel.dips, Some(100));
        assert!(text.contains(r#""drv":null"#), "{text}");
    }

    #[test]
    fn identifiers_the_log_scan_refuses_are_scrubbed() {
        let cases = [
            (
                "C:\\Users\\alice\\AppData\\x",
                "C:\\Users\\<user>\\AppData\\x",
            ),
            ("/home/bob/.cache", "/home/<user>/.cache"),
            ("C:\\Users\\Public\\x", "C:\\Users\\Public\\x"),
            ("USER=carol", "USER=<user>"),
            ("username: dave", "username: <user>"),
            ("mail me at a.b@example.com now", "mail me at <private> now"),
            ("git@github.com:o/r", "git@github.com:o/r"),
            ("mac 00:1A:2B:3C:4D:5E up", "mac <private> up"),
            ("from 8.8.8.8 ok", "from <private> ok"),
            ("lan 192.168.1.20 ok", "lan 192.168.1.20 ok"),
            ("driver 31.0.15.5", "driver 31.0.15.5"),
            ("id 123e4567-e89b-12d3-a456-426614174000", "id <private>"),
            ("serial number: ABC123XYZ", "serial number: <private>"),
            ("addr 2001:db8:85a3:0:0:8a2e:370:7334 x", "addr <private> x"),
            ("victory_gpu::host: 12.4 fps", "victory_gpu::host: 12.4 fps"),
        ];
        for (input, expected) in cases {
            assert_eq!(scrub_identifiers(input), expected, "{input}");
        }
    }

    /// The shared fixtures (`bench/valid`, `bench/invalid`), the same files the benchmark
    /// repo's Action is tested with.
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
        // The Action walks the schema in its own order (v, lv, p, …), not by key name.
        let text =
            std::fs::read_to_string(fixture_dir().join("valid/windows-nvidia-full.json")).unwrap();
        let mut v: Value = serde_json::from_str(&text).unwrap();
        v["lv"] = 5.into();
        v["cfg"]["up"] = "DLSS Q".into();
        assert_eq!(validate(&v).unwrap_err().code, "type");
        v["lv"] = "1.0.0".into();
        v["os"] = "bsd".into();
        v["diag"]["kp"] = "x".into();
        assert_eq!(validate(&v).unwrap_err().code, "range");
    }

    #[test]
    fn measurements_past_the_schema_s_limits_still_make_a_valid_payload() {
        let gpus = [gpu("NVIDIA GeForce RTX 5090", Vendor::Nvidia, 999.0)];
        let mut s = session();
        // An uncapped menu: readings above 1000 fps.
        let f = s.fps.as_mut().unwrap();
        (f.avg, f.med, f.p5, f.p1, f.bands) =
            (1480.2, 1500.0, 1300.0, 1210.0, [100, 0, 0, 0, 0, 0]);
        // Readings 25 times a second (iv 0.04) over the window.
        (f.n, f.iv) = (35_000, Some(0.04));
        s.mem = Mem {
            ram: Some(5000.0),
            vram: Some(400.0),
            vlim: Some(true),
        };
        s.tel.pmade = Some(u64::from(u32::MAX));
        s.tel.mguard = Some(u64::from(u32::MAX));
        s.tel.devrm = Some(5000);
        s.tel.shp = Some(1e9);
        s.diag.sw = u32::MAX;
        let mut machine = pc(&gpus);
        machine.ram_gb = Some(99_999.0);
        let p = payload(&s, &machine, "owner/repo", false, &[]);
        validate_text(&serde_json::to_string(&p).unwrap()).unwrap();
        let f = p.fps.as_ref().unwrap();
        assert_eq!((f.avg, f.med, f.iv), (1000.0, 1000.0, Some(0.04)));
        assert_eq!((p.ram, p.vram), (4096, 256));
        assert_eq!((p.mem.ram, p.mem.vram), (Some(4104.0), Some(256.5)));
        assert_eq!(
            (p.tel.pmade, p.tel.devrm, p.tel.shp),
            (Some(10_000_000), Some(1000), None)
        );
        assert_eq!(p.diag.sw, 1000);
        // A card of 12.4 GB is stated as 12: its peak is checked against 12.5, as the Action does.
        let mut machine = pc(&[gpu("NVIDIA GeForce RTX 4070", Vendor::Nvidia, 12.4)]);
        machine.ram_gb = Some(16.4);
        let mut s = session();
        s.mem.vram = Some(12.9);
        s.mem.ram = Some(24.4);
        let p = payload(&s, &machine, "owner/repo", false, &[]);
        validate_text(&serde_json::to_string(&p).unwrap()).unwrap();
        assert_eq!((p.mem.ram, p.mem.vram), (Some(24.0), Some(12.5)));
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
            .projects
            .iter()
            .find(|(_, p)| !p.builds.is_empty())
            .map(|(k, p)| (k.clone(), p.builds.keys().cloned().collect::<Vec<_>>()))
            .unwrap();
        let bucket = &agg.projects[&project].builds[&builds[0]].buckets[0];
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
        if let Some((m, tier)) = agg.tiers.iter().find(|(m, t)| {
            view.classes.iter().any(|c| &c.gpu == *t)
                && !view.classes.iter().any(|c| c.gpu == gpu_class(m))
        }) {
            let v = community(Some(&agg), &project, None, Some(m), &wanted, &os);
            assert_eq!(v.matched, Some("tier"));
            assert_eq!(&v.classes[v.yours.unwrap()].gpu, tier);
        }
    }

    #[test]
    fn frame_generation_and_other_systems_are_never_mixed_in() {
        let agg: Aggregate = serde_json::from_value(serde_json::json!({
            "v": 1, "generated": "2026-11-30", "threshold": {"early": 2, "accounts": 5, "pcs": 3},
            "tiers": {"RTX 4060": "RTX 4060 / 3070 tier"},
            "projects": {"owner/repo": {"builds": {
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
        let v = community(
            Some(&agg),
            "owner/repo",
            Some("git:aaaa"),
            Some("NVIDIA GeForce RTX 4060"),
            &wanted,
            "windows",
        );
        let class = v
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
        assert_eq!(v.matched, Some("model"));
        // Without the aggregate: says so, and nothing breaks.
        let none = community(
            None,
            "owner/repo",
            None,
            Some("RTX 4060"),
            &wanted,
            "windows",
        );
        assert_eq!(none.status, "missing");
        assert_eq!(none.your_class.as_deref(), Some("RTX 4060 class"));
    }

    #[test]
    fn a_zip_build_is_found_under_any_project() {
        let agg: Aggregate = serde_json::from_value(serde_json::json!({
            "v": 1, "projects": {"h:0123456789abcdef": {"builds": {"zip:ff": {"buckets": [
                {"cfg": {"os": "windows"}, "gpu": "RX 7900 XTX class", "n": 2, "pcs": 2, "level": "early"}
            ]}}}}
        }))
        .unwrap();
        let v = community(
            Some(&agg),
            "h:ffffffffffffffff",
            Some("zip:ff"),
            Some("AMD Radeon RX 7900 XTX"),
            &Wanted::default(),
            "windows",
        );
        assert_eq!(v.classes.len(), 1);
        assert_eq!(v.yours, Some(0));
        assert!(v.classes[0].rows[0].yours);
    }

    #[test]
    fn a_saved_log_is_scrubbed_and_plain() {
        let dir = std::env::temp_dir().join(format!("vil-bench-log-{}", std::process::id()));
        assert!(save_log(&dir, "owner_x", 1, Some(1), &[]).is_err());
        let lines: Vec<String> = vec![
            "\x1b[32m INFO\x1b[0m loading C:\\Users\\alice\\game".into(),
            "bob was here".into(),
        ];
        crate::job_log::write(&dir, "owner_x", "Playing", &lines, &[], true, false);
        let path = save_log(
            &dir,
            "owner_x",
            1,
            Some(1),
            &["bob".to_string(), "C:\\Users\\alice".to_string()],
        )
        .unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(!text.contains("alice") && !text.contains("bob"), "{text}");
        assert!(!text.contains('\u{1b}'));
        assert!(text.contains("<private> was here"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_newest_session_gets_the_play_log() {
        let dir = std::env::temp_dir().join(format!("vil-bench-older-{}", std::process::id()));
        crate::job_log::write(
            &dir,
            "owner_x",
            "Playing",
            &["frame".into()],
            &[],
            true,
            false,
        );
        // An Update after the Play overwrites the job log, not the Play's.
        crate::job_log::write(
            &dir,
            "owner_x",
            "Updated",
            &["pulled".into()],
            &[],
            false,
            false,
        );
        assert!(log_ready(&dir, "owner_x", 100, Some(100)));
        let path = save_log(&dir, "owner_x", 100, Some(100), &[]).unwrap();
        let text = std::fs::read_to_string(path).unwrap();
        assert!(text.contains("frame") && !text.contains("pulled"), "{text}");
        // An older session's log was overwritten by a later Play.
        assert!(!log_ready(&dir, "owner_x", 100, Some(200)));
        assert!(save_log(&dir, "owner_x", 100, Some(200), &[]).is_err());
        // A Play log written before the session started is not its log.
        assert!(!log_ready(&dir, "owner_x", u64::MAX, Some(u64::MAX)));
        assert!(!log_ready(&dir, "owner_x", 100, None));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
