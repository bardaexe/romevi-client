//! One Play, measured: what the launcher keeps of a session once the game closed. The last
//! [`KEPT`] records of each project are saved with the play statistics (play_stats.rs, in the
//! launcher's settings, never in the saves) and shown in the window (`SessionRecord` in
//! src/lib/types.ts).
//!
//! The field names are the community benchmark's ("bench-v1", docs/COMMUNITY-BENCHMARK.md), so a
//! record maps onto a submission one to one. The payload-only keys (`v`, `lv`, the hashed project
//! key `p`, `log`) are bench.rs's. `tel` and `diag` are filled from the renderer's own lines
//! (telemetry.rs); `None` there, and in every other optional field, means "not known".

use serde::{Deserialize, Serialize};

/// Records kept per project, newest last.
pub const KEPT: usize = 20;

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SessionRecord {
    /// When the Play started, in seconds since 1970. Local only: never part of a submission.
    pub at: u64,
    /// The build: `git:<40 hex>` (the commit built), `zip:<64 hex>` (SHA-256 of the imported
    /// archive), or `None` when the launcher does not know it (a local program, an older import).
    pub b: Option<String>,
    /// `windows`, `macos` or `linux` (Rust's `std::env::consts::OS`).
    pub os: String,
    /// The OS version, e.g. `10.0.26100`.
    pub osb: Option<String>,
    /// The runner a Mac played through (`crossover`, `wine`); `None` when the game ran natively.
    pub run: Option<String>,
    /// The main graphics card's model (system.rs `main_gpu`).
    pub gpu: Option<String>,
    /// `nvidia`, `amd`, `intel`, `apple` or `other`.
    pub gvend: String,
    /// The graphics driver's version.
    pub drv: Option<String>,
    /// The main card's video memory and the system memory, in whole GB.
    pub vram: Option<u32>,
    pub ram: Option<u32>,
    pub cpu: Option<String>,
    /// How the launcher started the build.
    pub cfg: LaunchCfg,
    /// The frame rate after the warm-up; `None` without renderer readings.
    pub fps: Option<FpsStats>,
    /// Seconds the game ran, summed over every start of this Play (F1 restarts included).
    pub len: u64,
    pub exit: ExitKind,
    /// The last process's exit code, and on Linux and macOS the signal that ended it.
    pub code: Option<i32>,
    pub signal: Option<i32>,
    /// How many times the game was started in this Play (1, plus the F1 menu's restarts).
    pub starts: u32,
    pub mem: MemPeak,
    pub tel: Option<Telemetry>,
    pub diag: Option<Diag>,
}

impl SessionRecord {
    /// An empty text is not a value: every optional text that is empty becomes `None` (the
    /// benchmark refuses ""), and `fps.t1` stays within the session's length.
    pub fn tidy(&mut self) {
        fn none_if_empty(value: &mut Option<String>) {
            if value.as_deref().is_some_and(|v| v.trim().is_empty()) {
                *value = None;
            }
        }
        for value in [
            &mut self.b,
            &mut self.osb,
            &mut self.run,
            &mut self.gpu,
            &mut self.drv,
            &mut self.cpu,
            &mut self.cfg.up,
            &mut self.cfg.preset,
            &mut self.cfg.msav,
        ] {
            none_if_empty(value);
        }
        if let Some(tel) = &mut self.tel {
            none_if_empty(&mut tel.rv);
        }
        if let Some(diag) = &mut self.diag {
            none_if_empty(&mut diag.agi);
        }
        if let Some(fps) = &mut self.fps {
            fps.t1 = fps.t1.min(self.len.max(fps.t0));
            fps.t0 = fps.t0.min(fps.t1);
        }
    }
}

/// The launch configuration the launcher actually used. `None`: not known (set in the game's own
/// menu, or by the build's own defaults).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LaunchCfg {
    /// Ray tracing (`VICTORY_BVH_BUILDER`).
    pub rt: Option<bool>,
    /// The upscaler: `dlss-q`, `dlss-b`, `dlss-p`, `dlss-up`, `dlaa`, `metalfx`, `fsr`.
    pub up: Option<String>,
    /// Frame generation.
    pub fg: Option<bool>,
    /// The launch preset's name, when one was chosen.
    pub preset: Option<String>,
    /// Render scale (`VICTORY_RENDER_SCALE`).
    pub scale: Option<f64>,
    /// Started as an Xbox Series S.
    pub ss: Option<bool>,
    /// The memory saver: `normal`, `light` or `very-light`.
    pub msav: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FpsStats {
    /// Readings used.
    pub n: u32,
    /// Seconds from the Play's start to the first and last reading used.
    pub t0: u64,
    pub t1: u64,
    pub avg: f64,
    pub med: f64,
    pub p5: f64,
    pub p1: f64,
    /// The share of readings in each band of play_stats.rs `BANDS`, highest first, in percent
    /// (largest remainder, so they sum to exactly 100).
    pub bands: Vec<u32>,
    /// The median seconds between readings, as measured; `None` with fewer than two.
    pub iv: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExitKind {
    /// The game exited by itself with success.
    Ok,
    /// It ended with an error code or a crash signal.
    Crash,
    /// The player pressed Stop.
    Stopped,
    /// Ended by the launcher (the F1 menu's restart) or from outside, not by the player.
    Killed,
    /// Not known: no exit status, or a Mac runner whose own exit says nothing about the game.
    #[default]
    Unknown,
}

/// Peak memory of the game's process, in GB to one decimal.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemPeak {
    pub ram: Option<f64>,
    /// Sampled about every 2 seconds (Windows' GPU process memory counters): approximate.
    pub vram: Option<f64>,
    /// The video memory peak reached about the card's limit (95 %).
    pub vlim: Option<bool>,
}

/// The build's own telemetry, from its log lines (telemetry.rs). Every field `None` when this
/// build did not print it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Telemetry {
    /// The renderer's or build's version string.
    pub rv: Option<String>,
    /// Seconds to the first frame.
    pub ttff: Option<f64>,
    /// Seconds of the launcher's shader preparation before Play.
    pub shp: Option<f64>,
    /// Pipelines made, and loaded from the cache.
    pub pmade: Option<u32>,
    pub ploaded: Option<u32>,
    /// Pipeline-library rejections.
    pub prej: Option<u32>,
    /// Pipelines refused (0x8007000E).
    pub prefused: Option<u32>,
    /// Memory-guard warnings.
    pub mguard: Option<u32>,
    /// Device removed or hung.
    pub devrm: Option<u32>,
    /// Readings under half the session's median after the warm-up (filled by play_stats.rs).
    pub dips: Option<u32>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Diag {
    /// Known-problem ids that fired.
    pub kp: Option<Vec<String>>,
    /// Diagnose fix ids applied this session.
    pub fix: Option<Vec<String>>,
    /// The Agility SDK version in use.
    pub agi: Option<String>,
    /// How many `VICTORY_`/`KLBF_` switches the launcher set.
    pub sw: Option<u32>,
}

/// How a process ended, from its `ExitStatus` (platform::exit_signal for the signal).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ProcessExit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl ProcessExit {
    pub(crate) fn of(status: &std::process::ExitStatus) -> Self {
        Self {
            code: status.code(),
            signal: crate::platform::exit_signal(status),
        }
    }
}

/// Signals that end a process from outside (SIGKILL, SIGTERM, SIGHUP, SIGINT): not a crash.
const ENDED_FROM_OUTSIDE: &[i32] = &[9, 15, 1, 2];

/// The exit of a Play, from its last process. The player's Stop wins, then the launcher's own
/// ending (the F1 menu's restart); a Mac runner's exit is not the game's, so it is unknown.
pub fn classify(
    exit: Option<ProcessExit>,
    stopped_by_player: bool,
    ended_by_launcher: bool,
    through_runner: bool,
) -> ExitKind {
    if stopped_by_player {
        return ExitKind::Stopped;
    }
    if ended_by_launcher {
        return ExitKind::Killed;
    }
    let Some(exit) = exit else {
        return ExitKind::Unknown;
    };
    if through_runner {
        return ExitKind::Unknown;
    }
    match (exit.code, exit.signal) {
        (Some(0), _) => ExitKind::Ok,
        (_, Some(signal)) if ENDED_FROM_OUTSIDE.contains(&signal) => ExitKind::Killed,
        (None, None) => ExitKind::Unknown,
        _ => ExitKind::Crash,
    }
}

/// The build identity from `built-from.txt` (a commit, `source` or `zip`) and an imported
/// archive's SHA-256, when one was recorded.
pub fn build_id(built_from: Option<&str>, archive_sha256: Option<&str>) -> Option<String> {
    let hex = |s: &str, len: usize| {
        s.len() == len && s.bytes().all(|b| b.is_ascii_hexdigit()) && !s.is_empty()
    };
    if let Some(sha) = archive_sha256.map(str::trim).filter(|s| hex(s, 64)) {
        return Some(format!("zip:{}", sha.to_ascii_lowercase()));
    }
    let commit = built_from?.trim();
    hex(commit, 40).then(|| format!("git:{}", commit.to_ascii_lowercase()))
}

/// The SHA-256 of a file, in lowercase hex.
pub fn sha256_file(path: &std::path::Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut file = std::fs::File::open(path)?;
    let mut context = ring::digest::Context::new(&ring::digest::SHA256);
    let mut buffer = vec![0; 1 << 16];
    loop {
        let read = file.read(&mut buffer)?;
        if read == 0 {
            break;
        }
        context.update(&buffer[..read]);
    }
    Ok(context
        .finish()
        .as_ref()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

/// A switch's value among the environment the launcher set; the last setting wins.
fn env<'a>(envs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    envs.iter()
        .rev()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.trim())
}

fn on(value: &str) -> bool {
    !matches!(value, "" | "0" | "false" | "off")
}

/// What the launcher set at the game's last start, read back as a [`LaunchCfg`].
pub struct LaunchFacts<'a> {
    /// The environment variables set on the game's command.
    pub envs: &'a [(String, String)],
    /// Its arguments.
    pub args: &'a [String],
    /// The F1 menu's file at the session's end, for a build started through its own `play`
    /// (it applies the menu itself and drops the launcher's switches).
    pub native_menu: Option<&'a str>,
    /// DLSS runs through MetalFX (a Mac through a runner).
    pub metalfx: bool,
    pub preset: Option<&'a str>,
    pub memory_saver: Option<&'a str>,
}

/// The DLSS mode's short name in a configuration (`quality` is `dlss-q`).
fn dlss_mode(mode: Option<&str>) -> String {
    match mode.map(str::to_ascii_lowercase).as_deref() {
        Some("quality") => "dlss-q".into(),
        Some("balanced") => "dlss-b".into(),
        Some("performance") => "dlss-p".into(),
        Some("ultra_performance" | "ultraperformance" | "ultra-performance") => "dlss-up".into(),
        Some("dlaa") => "dlaa".into(),
        _ => "dlss".into(),
    }
}

pub fn launch_cfg(facts: &LaunchFacts) -> LaunchCfg {
    let envs = facts.envs;
    // Ray tracing is opt-in in these builds: no switch, no ray tracing.
    let rt = Some(env(envs, "VICTORY_BVH_BUILDER").is_some_and(on));
    let menu: Option<Vec<(String, String)>> = facts.native_menu.map(|text| {
        text.lines()
            .filter_map(|line| line.trim().split_once('='))
            .map(|(k, v)| (k.trim().to_string(), v.trim().to_string()))
            .collect()
    });
    let source = menu.as_deref().unwrap_or(envs);
    let dlss = env(source, "VICTORY_DLSS").is_some_and(on);
    let up = if dlss && facts.metalfx {
        Some("metalfx".to_string())
    } else if dlss {
        Some(dlss_mode(env(source, "VICTORY_DLSS_MODE")))
    } else if env(envs, "VICTORY_FSR_DLL").is_some() {
        Some("fsr".to_string())
    } else {
        // The title's own upscaler may still run: not known.
        None
    };
    let fg = Some(env(source, "VICTORY_FRAMEGEN").is_some_and(on));
    let scale = env(envs, "VICTORY_RENDER_SCALE")
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0);
    let console = facts
        .args
        .iter()
        .position(|a| a == "--console")
        .and_then(|i| facts.args.get(i + 1))
        .map(String::as_str)
        .or_else(|| facts.args.iter().find_map(|a| a.strip_prefix("--console=")));
    let ss = console.map(|c| c == "series-s");
    LaunchCfg {
        rt,
        up,
        fg,
        preset: facts.preset.map(str::to_owned),
        scale,
        ss,
        msav: facts.memory_saver.map(str::to_owned),
    }
}

/// Gigabytes to one decimal.
#[allow(dead_code)] // The process memory sampling fills `mem`.
pub fn gb(bytes: u64) -> f64 {
    (bytes as f64 / (1024.0 * 1024.0 * 1024.0) * 10.0).round() / 10.0
}

/// Whether a video memory peak reached about the card's limit.
#[allow(dead_code)]
pub fn vram_limit(peak_gb: Option<f64>, card_gb: Option<f64>) -> Option<bool> {
    let (peak, card) = (peak_gb?, card_gb.filter(|c| *c > 0.0)?);
    Some(peak >= card * 0.95)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exit(code: Option<i32>, signal: Option<i32>) -> Option<ProcessExit> {
        Some(ProcessExit { code, signal })
    }

    #[test]
    fn exits_are_classified_with_the_players_stop_first() {
        assert_eq!(
            classify(exit(Some(0), None), false, false, false),
            ExitKind::Ok
        );
        assert_eq!(
            classify(exit(Some(1), None), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(Some(-1073741819), None), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(None, Some(11)), false, false, false),
            ExitKind::Crash
        );
        assert_eq!(
            classify(exit(None, Some(9)), false, false, false),
            ExitKind::Killed
        );
        assert_eq!(
            classify(exit(Some(1), None), true, false, false),
            ExitKind::Stopped
        );
        assert_eq!(
            classify(exit(Some(1), None), true, true, true),
            ExitKind::Stopped
        );
        assert_eq!(
            classify(exit(Some(1), None), false, true, false),
            ExitKind::Killed
        );
        assert_eq!(classify(None, false, false, false), ExitKind::Unknown);
        assert_eq!(
            classify(exit(Some(0), None), false, false, true),
            ExitKind::Unknown
        );
        assert_eq!(
            classify(exit(None, None), false, false, false),
            ExitKind::Unknown
        );
    }

    #[test]
    fn build_ids_are_a_commit_or_the_archives_hash() {
        let commit = "3F9C2E1A".repeat(5);
        assert_eq!(
            build_id(Some(&format!("{commit}\n")), None),
            Some(format!("git:{}", commit.to_ascii_lowercase()))
        );
        assert_eq!(build_id(Some("source"), None), None);
        assert_eq!(build_id(Some("zip"), None), None);
        assert_eq!(build_id(Some("abc123"), None), None);
        assert_eq!(build_id(None, None), None);
        let sha = "ab".repeat(32);
        assert_eq!(
            build_id(Some("zip"), Some(&sha)),
            Some(format!("zip:{sha}"))
        );
        assert_eq!(build_id(Some("source"), Some("not hex")), None);
    }

    #[test]
    fn a_files_sha256_is_its_digest() {
        let dir = std::env::temp_dir().join(format!("vil-sha-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("build.zip");
        std::fs::write(&file, b"abc").unwrap();
        assert_eq!(
            sha256_file(&file).unwrap(),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        let big = vec![7u8; 200_000];
        std::fs::write(&file, &big).unwrap();
        let expected: String = ring::digest::digest(&ring::digest::SHA256, &big)
            .as_ref()
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        assert_eq!(sha256_file(&file).unwrap(), expected);
        std::fs::remove_dir_all(dir).unwrap();
        assert!(sha256_file(std::path::Path::new("/no/such/file.zip")).is_err());
    }

    fn pairs(list: &[(&str, &str)]) -> Vec<(String, String)> {
        list.iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect()
    }

    #[test]
    fn the_launch_configuration_is_read_from_what_was_set() {
        let envs = pairs(&[
            ("VICTORY_BVH_BUILDER", "1"),
            ("VICTORY_DLSS", "1"),
            ("VICTORY_DLSS_MODE", "quality"),
            ("VICTORY_FRAMEGEN", "1"),
            ("VICTORY_RENDER_SCALE", "0.75"),
        ]);
        let args: Vec<String> = ["run", "x", "--console", "series-s"]
            .map(String::from)
            .to_vec();
        let cfg = launch_cfg(&LaunchFacts {
            envs: &envs,
            args: &args,
            native_menu: None,
            metalfx: false,
            preset: Some("Balanced"),
            memory_saver: Some("light"),
        });
        assert_eq!(
            cfg,
            LaunchCfg {
                rt: Some(true),
                up: Some("dlss-q".into()),
                fg: Some(true),
                preset: Some("Balanced".into()),
                scale: Some(0.75),
                ss: Some(true),
                msav: Some("light".into()),
            }
        );
        // Nothing set: ray tracing and frame generation are off, the upscaler is not known.
        let none = launch_cfg(&LaunchFacts {
            envs: &[],
            args: &["--console=series-x".to_string()],
            native_menu: None,
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(none.rt, Some(false));
        assert_eq!(none.fg, Some(false));
        assert_eq!(none.up, None);
        assert_eq!(none.ss, Some(false));
        assert_eq!(none.scale, None);
        // The FSR DLL, and DLSS through MetalFX.
        let fsr = pairs(&[
            ("VICTORY_FSR_DLL", "C:/fsr.dll"),
            ("VICTORY_BVH_BUILDER", "0"),
        ]);
        let cfg = launch_cfg(&LaunchFacts {
            envs: &fsr,
            args: &[],
            native_menu: None,
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(
            (cfg.up.as_deref(), cfg.rt, cfg.ss),
            (Some("fsr"), Some(false), None)
        );
        let mac = pairs(&[("VICTORY_DLSS", "1")]);
        let cfg = launch_cfg(&LaunchFacts {
            envs: &mac,
            args: &[],
            native_menu: None,
            metalfx: true,
            preset: None,
            memory_saver: None,
        });
        assert_eq!(cfg.up.as_deref(), Some("metalfx"));
        // A build started through its own play: the F1 menu's file at the end says.
        let cfg = launch_cfg(&LaunchFacts {
            envs: &[],
            args: &[],
            native_menu: Some(
                "VICTORY_DLSS=1\nVICTORY_DLSS_MODE=performance\nVICTORY_FRAMEGEN=1\n",
            ),
            metalfx: false,
            preset: None,
            memory_saver: None,
        });
        assert_eq!((cfg.up.as_deref(), cfg.fg), (Some("dlss-p"), Some(true)));
    }

    #[test]
    fn memory_is_in_gigabytes_and_the_limit_is_95_percent_of_the_card() {
        assert_eq!(gb(11 * 1024 * 1024 * 1024 + 400 * 1024 * 1024), 11.4);
        assert_eq!(vram_limit(Some(11.5), Some(12.0)), Some(true));
        assert_eq!(vram_limit(Some(11.3), Some(12.0)), Some(false));
        assert_eq!(vram_limit(None, Some(12.0)), None);
        assert_eq!(vram_limit(Some(3.0), None), None);
        assert_eq!(vram_limit(Some(3.0), Some(0.0)), None);
    }

    #[test]
    fn tidy_records_have_no_empty_texts_and_no_reading_after_the_end() {
        let mut record = SessionRecord {
            gpu: Some(" ".into()),
            cpu: Some("CPU".into()),
            cfg: LaunchCfg {
                preset: Some(String::new()),
                ..Default::default()
            },
            tel: Some(Telemetry {
                rv: Some(String::new()),
                ..Default::default()
            }),
            len: 300,
            fps: Some(FpsStats {
                t0: 130,
                t1: 302,
                ..Default::default()
            }),
            ..Default::default()
        };
        record.tidy();
        assert_eq!((record.gpu, record.cpu.as_deref()), (None, Some("CPU")));
        assert_eq!(record.cfg.preset, None);
        assert_eq!(record.tel.unwrap().rv, None);
        let fps = record.fps.unwrap();
        assert_eq!((fps.t0, fps.t1), (130, 300));
    }

    #[test]
    fn records_serialize_with_the_benchmark_keys() {
        let record = SessionRecord {
            exit: ExitKind::Stopped,
            ..Default::default()
        };
        let json = serde_json::to_value(&record).unwrap();
        for key in [
            "b", "os", "osb", "run", "gpu", "gvend", "drv", "vram", "ram", "cpu", "cfg", "fps",
            "len", "exit", "mem", "tel", "diag",
        ] {
            assert!(json.get(key).is_some(), "{key}");
        }
        assert_eq!(json["exit"], "stopped");
        // Older or newer records read back, missing fields as unknown.
        let back: SessionRecord = serde_json::from_str(r#"{"exit":"ok","len":5}"#).unwrap();
        assert_eq!((back.exit, back.len, back.fps), (ExitKind::Ok, 5, None));
    }
}
