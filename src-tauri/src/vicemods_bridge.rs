//! The launcher's side of the contract with Vice Mods VI and vm6's loaders (schema 1).
//!
//! - §1 [`write_list`]: `%APPDATA%\VILauncher\vicemods.json`, the builds installed here, so
//!   Vice Mods VI finds them without the player picking a program. Rewritten atomically when
//!   the list changes (a build installed, updated or removed, the game folder or a preset
//!   changed), and only while Vice Mods VI is installed.
//! - §2 [`write_profile`]: `launcher-profile.json` beside `larp.exe`, the save and cache folders
//!   and the player's larp options, so a modded start through Vice Mods VI uses the launcher's
//!   saves. Written before every modded Play and on install or update.
//! - §3 [`Link`]: the `vicemods://` links the launcher sends, built only from checked parts.
//! - §4 [`BuildState`]: what the status file (vicemods_status.rs) says about one build.
//!
//! Revision 2: a preset is a Vice Mods VI profile; the launcher keeps only which one each build
//! plays with (`Saved::vicemods_presets`) and never a mod list of its own.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::vicemods_status::{Install, Status};

/// The schema written and read.
const SCHEMA: u32 = 1;
/// The launcher profile's largest size, as the bootstrap reads it.
const PROFILE_LIMIT: usize = 64 * 1024;
/// The larp options a launcher profile may carry (§2); the bootstrap ignores any other.
pub(crate) const PROFILE_ENV: &[&str] = &[
    "LARP_FRAME_RATE",
    "LARP_CONTROLS",
    "LARP_PROMPTS",
    "LARP_MOUSE_CAMERA",
    "LARP_KEYBOARD_DRIVING",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_DS_TRIGGERS",
    "LARP_DLSS_PRESET",
    "LARP_FSR_AUTO_EXPOSURE",
    "LARP_PIPELINE_WAIT_MS",
    "LARP_STREAM_BUDGET",
    "LARP_CONSOLE",
    "LARP_SKIP_INTRO",
];
pub(crate) const PROFILE_FILE: &str = "launcher-profile.json";

// --- Runtimes -------------------------------------------------------------------------------

/// The runtime a build is, as the contract names it: `cnf-larp`, `darner`, `revictory` or
/// `victory`.
pub(crate) fn runtime_of(repo: &str, program: &Path) -> &'static str {
    let stem = program
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if crate::launch_profile::for_program(program).is_some_and(|p| p.id == "larp")
        || stem == "larp"
        || stem == "larp-nerr"
    {
        "cnf-larp"
    } else if stem == "darner" {
        "darner"
    } else if repo.to_ascii_lowercase().contains("revictory") {
        "revictory"
    } else {
        "victory"
    }
}

/// Whether a Vice Mods VI loader starts this runtime (vm6-mod's `mod-loaders/`).
pub(crate) fn has_loader(runtime: &str) -> bool {
    matches!(runtime, "cnf-larp" | "darner" | "revictory")
}

/// The runtime's name in the window ("Not for Darner").
pub(crate) fn runtime_name(runtime: &str) -> &'static str {
    match runtime {
        "cnf-larp" => "larp",
        "darner" => "Darner",
        "revictory" => "ReVIctory",
        _ => "VIctory",
    }
}

// --- §1 vicemods.json -----------------------------------------------------------------------

/// One installed build, as Vice Mods VI reads it.
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct ListBuild {
    pub id: String,
    pub name: String,
    pub runtime: &'static str,
    pub program: String,
    /// The launcher profile's path beside the program (§2).
    pub launcher_profile: String,
    /// The Vice Mods VI profile ("preset") the player chose for this build; None plays clean.
    pub profile: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct List<'a> {
    schema: u32,
    launcher: &'static str,
    launcher_version: &'static str,
    updated_at: String,
    game_root: Option<String>,
    builds: &'a [ListBuild],
}

/// The list's text, with `updated_at` the time written.
pub(crate) fn list_json(
    builds: &[ListBuild],
    game_root: Option<&Path>,
    updated_at: &str,
) -> String {
    let list = List {
        schema: SCHEMA,
        launcher: "VILauncher",
        launcher_version: env!("CARGO_PKG_VERSION"),
        updated_at: updated_at.to_owned(),
        game_root: game_root
            .filter(|p| p.is_absolute())
            .map(|p| p.display().to_string()),
        builds,
    };
    serde_json::to_string_pretty(&list).unwrap_or_default()
}

/// Writes the list when it differs from the last one written (its time aside).
pub(crate) fn sync_list(builds: &[ListBuild], game_root: Option<&Path>) {
    use std::sync::Mutex;
    static LAST: Mutex<String> = Mutex::new(String::new());
    let body = list_json(builds, game_root, "");
    let mut last = LAST.lock().unwrap();
    if *last == body {
        return;
    }
    let text = list_json(builds, game_root, &utc_now());
    match write_atomic(&list_path(), &text) {
        Ok(()) => *last = body,
        Err(error) => eprintln!("Could not write vicemods.json: {error}"),
    }
}

/// The list's path: the launcher's settings folder.
pub(crate) fn list_path() -> PathBuf {
    crate::settings_store::folder().join("vicemods.json")
}

/// Writes `text` to `path` as a new file, then renames it over the old one.
pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let temporary = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&temporary, text)?;
    std::fs::rename(&temporary, path).inspect_err(|_| {
        let _ = std::fs::remove_file(&temporary);
    })
}

/// The time as the contract writes it: `2026-12-08T20:00:00Z`.
pub(crate) fn utc_now() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    utc(secs)
}

fn utc(secs: u64) -> String {
    let days = (secs / 86_400) as i64;
    let rest = secs % 86_400;
    // Howard Hinnant's civil-from-days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3600,
        rest / 60 % 60,
        rest % 60
    )
}

// --- §2 launcher-profile.json ---------------------------------------------------------------

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LauncherProfile {
    schema: u32,
    owner: &'static str,
    data_dir: String,
    cache_dir: String,
    shader_replace_dir: Option<String>,
    env: std::collections::BTreeMap<String, String>,
}

/// A value the bootstrap takes: at most 64 printable ASCII characters.
fn plain_value(v: &str) -> bool {
    v.len() <= 64 && v.bytes().all(|b| (0x20..0x7f).contains(&b))
}

/// The launcher profile for a start the launcher would make with `command` (larp's launch
/// profile, launch_profile.rs): its data and cache folders, its shader replacements' folder,
/// and the allowlisted larp options it sets. None when the command names no data or cache
/// folder, or one that is not absolute.
pub(crate) fn profile_from(command: &Command) -> Option<LauncherProfile> {
    let mut data = None;
    let mut cache = None;
    let mut replace = None;
    let mut env = std::collections::BTreeMap::new();
    for (key, value) in command.get_envs() {
        let (Some(key), Some(value)) = (key.to_str(), value.and_then(|v| v.to_str())) else {
            continue;
        };
        match key {
            "LARP_DATA_DIR" => data = Some(value.to_owned()),
            "LARP_CACHE_DIR" => cache = Some(value.to_owned()),
            "LARP_SHADER_REPLACE" => replace = Some(value.to_owned()),
            _ if PROFILE_ENV.contains(&key) && plain_value(value) => {
                env.insert(key.to_owned(), value.to_owned());
            }
            _ => {}
        }
    }
    let absolute = |p: &String| Path::new(p).is_absolute();
    let (data, cache) = (data.filter(absolute)?, cache.filter(absolute)?);
    Some(LauncherProfile {
        schema: SCHEMA,
        owner: "VILauncher",
        data_dir: data,
        cache_dir: cache,
        shader_replace_dir: replace.filter(absolute),
        env,
    })
}

/// Writes the launcher profile beside `program`, its folders made first (the bootstrap
/// refuses folders that do not exist). Returns the file written.
pub(crate) fn write_profile(program: &Path, profile: &LauncherProfile) -> Result<PathBuf, String> {
    let dir = program
        .parent()
        .ok_or_else(|| "the program has no folder".to_owned())?;
    for folder in [&profile.data_dir, &profile.cache_dir] {
        std::fs::create_dir_all(folder).map_err(|e| format!("{folder}: {e}"))?;
    }
    let text = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
    if text.len() > PROFILE_LIMIT {
        return Err("the launcher profile is larger than 64 KiB".into());
    }
    let path = dir.join(PROFILE_FILE);
    write_atomic(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(path)
}

// --- §3 links -------------------------------------------------------------------------------

/// A profile's or an install's id in Vice Mods VI: 1 to 64 letters, digits, `-` and `_`.
pub(crate) fn is_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// A build's id (§1): `[a-z0-9_.-]{1,64}`.
pub(crate) fn is_build_id(s: &str) -> bool {
    (1..=64).contains(&s.len())
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_.-".contains(&b))
}

fn encode(s: &str) -> String {
    url::form_urlencoded::byte_serialize(s.as_bytes()).collect()
}

/// A link the window asks the launcher to send.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Link {
    /// Game installs, with detection (VILauncher's list included).
    Detect,
    /// A mod's page in the app.
    Mod { mod_ref: String },
    /// The app's install dialog for a mod, into `profile` when given.
    Install {
        mod_ref: String,
        version: Option<String>,
        profile: Option<String>,
    },
    /// A profile in the app (Edit in Vice Mods VI).
    Profile { profile: String },
    /// A new profile for an install.
    ProfileNew { install: String, name: String },
    /// A mod on or off in a profile.
    ProfileMod {
        profile: String,
        mod_ref: String,
        on: bool,
    },
    /// The app's import dialog for a profile code.
    ProfileImport { install: String },
}

/// The `vicemods://` text of `link`, or Err for anything the app would refuse.
pub(crate) fn link_text(link: &Link) -> Result<String, String> {
    let bad = || msg_str!("Vice Mods VI would not take this link.").to_owned();
    let reference = |r: &str| -> Result<(String, String), String> {
        let (owner, slug) = r.split_once('/').ok_or_else(bad)?;
        (crate::vice_mods::is_handle(owner) && crate::vice_mods::is_slug(slug))
            .then(|| (owner.to_owned(), slug.to_owned()))
            .ok_or_else(bad)
    };
    let id = |s: &str| is_id(s).then(|| s.to_owned()).ok_or_else(bad);
    Ok(match link {
        Link::Detect => "vicemods://games/detect?src=vilauncher".to_owned(),
        Link::Mod { mod_ref } => crate::vice_mods::link("mod", mod_ref, None)?,
        Link::Install {
            mod_ref,
            version,
            profile,
        } => {
            let base = crate::vice_mods::link("install", mod_ref, version.as_deref())?;
            match profile {
                Some(p) => format!("{base}?profile={}&src=vilauncher", id(p)?),
                None => base,
            }
        }
        Link::Profile { profile } => format!("vicemods://profile/{}?src=vilauncher", id(profile)?),
        Link::ProfileNew { install, name } => {
            let name = name.trim();
            if name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control) {
                return Err(bad());
            }
            format!(
                "vicemods://profile/new?install={}&name={}&src=vilauncher",
                id(install)?,
                encode(name)
            )
        }
        Link::ProfileMod {
            profile,
            mod_ref,
            on,
        } => {
            let (owner, slug) = reference(mod_ref)?;
            format!(
                "vicemods://profile/{}/mod/{owner}/{slug}?on={on}&src=vilauncher",
                id(profile)?
            )
        }
        Link::ProfileImport { install } => {
            format!(
                "vicemods://profile/import?install={}&src=vilauncher",
                id(install)?
            )
        }
    })
}

/// The modded Play link (§3): `build` resolved by the app through vicemods.json.
pub(crate) fn play_link(build: &str, profile: Option<&str>) -> Result<String, String> {
    if !is_build_id(build) || profile.is_some_and(|p| !is_id(p)) {
        return Err(msg_str!("Vice Mods VI would not take this link.").to_owned());
    }
    let mut link = format!("vicemods://play?mode=modded&build={build}");
    if let Some(p) = profile {
        link.push_str(&format!("&profile={p}"));
    }
    link.push_str("&src=vilauncher");
    Ok(link)
}

/// The link a feature needs in `supports` (an older app handles only mod and install).
pub(crate) fn needs(link: &Link) -> Option<&'static str> {
    match link {
        Link::Detect => Some("games/detect"),
        Link::Mod { .. } => None,
        Link::Install { profile, .. } => profile.as_ref().map(|_| "install?profile"),
        Link::Profile { .. } => Some("profile"),
        Link::ProfileNew { .. } => Some("profile/new"),
        Link::ProfileMod { .. } => Some("profile/mod"),
        Link::ProfileImport { .. } => Some("profile/import"),
    }
}

/// Sends a link to the app (its `vicemods://` scheme).
pub(crate) fn send(text: &str) -> Result<(), String> {
    if !crate::vice_mods::detect().scheme {
        return Err(msg_str!("Vice Mods VI is not installed on this PC.").into());
    }
    crate::platform::open_url(text)
}

// --- §4 one build's state -------------------------------------------------------------------

/// Where a build stands with Vice Mods VI: the one next step the window shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Step {
    /// Vice Mods VI is not installed.
    Missing,
    /// Installed, no session (or not a tester yet).
    SignedOut,
    /// Signed in; this build is not set up there.
    NotLinked,
    /// Signed in, the build is set up.
    Ready,
    /// An older app: no status file.
    Unknown,
}

pub(crate) fn step(installed: bool, status: Option<&Status>, install: Option<&Install>) -> Step {
    match (installed, status) {
        (false, _) => Step::Missing,
        (true, None) => Step::Unknown,
        (true, Some(s)) if !s.signed_in() || !s.tester => Step::SignedOut,
        (true, Some(_)) if install.is_none() => Step::NotLinked,
        _ => Step::Ready,
    }
}

/// A mod of a preset, for the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PresetMod {
    #[serde(rename = "ref")]
    pub reference: String,
    pub version: String,
    pub on: bool,
    /// Its loaders include this build's runtime (or the app did not say).
    pub works: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PresetView {
    pub id: String,
    pub name: String,
    /// Mods on in it.
    pub count: usize,
}

/// Whether a mod's `loaders` load on `runtime`; an empty list (an app that did not say) does.
pub(crate) fn works_on(loaders: &[String], runtime: &str) -> bool {
    loaders.is_empty() || loaders.iter().any(|l| l == runtime || l == "vm6-native-v1")
}

/// The presets of `install`, and the mods of `preset` with whether each loads on `runtime`.
pub(crate) fn presets_of(
    install: &Install,
    preset: Option<&str>,
    runtime: &str,
) -> (Vec<PresetView>, Vec<PresetMod>) {
    let presets = install
        .profiles
        .iter()
        .map(|p| PresetView {
            id: p.id.clone(),
            name: p.name.clone(),
            count: p.mods.iter().filter(|m| m.on).count(),
        })
        .collect();
    let mods = preset
        .and_then(|id| install.profiles.iter().find(|p| p.id == id))
        .map(|p| {
            p.mods
                .iter()
                .map(|m| PresetMod {
                    reference: m.reference.clone(),
                    version: m.version.clone(),
                    on: m.on,
                    works: works_on(&m.loaders, runtime),
                })
                .collect()
        })
        .unwrap_or_default();
    (presets, mods)
}

/// Whether Vice Mods VI is installed, asked of the registry at most every few seconds.
pub(crate) fn app_installed() -> bool {
    use std::sync::{Mutex, OnceLock};
    use std::time::{Duration, Instant};
    static LAST: OnceLock<Mutex<Option<(Instant, bool)>>> = OnceLock::new();
    let mut last = LAST.get_or_init(|| Mutex::new(None)).lock().unwrap();
    if let Some((at, installed)) = *last {
        if at.elapsed() < Duration::from_secs(5) {
            return installed;
        }
    }
    let installed = crate::vice_mods::detect().installed;
    *last = Some((Instant::now(), installed));
    installed
}

/// One installed build on the Mods tab and its Overview's Mods row.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildView {
    pub repo: String,
    pub name: String,
    /// The build's id in vicemods.json.
    pub id: String,
    /// Its runtime's name in the window (larp, Darner, …).
    pub runtime: &'static str,
    /// A Vice Mods VI loader starts it; otherwise "Mods aren't available for this build yet".
    pub loader: bool,
    pub step: Step,
    /// The app knows presets (its status file lists `profile` in `supports`).
    pub presets_known: bool,
    /// The links the app takes (`supports`): each feature is shown only with its own entry.
    pub supports: Vec<String>,
    /// The app's install for this build, for "New preset" and "Import".
    pub install: Option<String>,
    /// The preset it plays with (None = clean Play), and its name and mods on.
    pub preset: Option<String>,
    pub preset_name: Option<String>,
    pub count: usize,
    pub presets: Vec<PresetView>,
    /// The mods of the preset.
    pub mods: Vec<PresetMod>,
    /// The mods installed in the app for this build (`owner/slug`), for the cards' Installed.
    pub library: Vec<String>,
}

/// A build as the window shows it, from the player's choice (`chosen`) and what the app says.
/// A chosen preset the app no longer lists reads as None (Play is then clean).
pub(crate) fn build_view(
    repo: &str,
    name: &str,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    installed: bool,
    status: Option<&Status>,
) -> BuildView {
    let runtime = runtime_of(repo, program);
    let install = status.and_then(|s| s.install_for(id, Some(program)));
    let presets_known = status.is_some_and(|s| s.supports("profile"));
    let preset = chosen
        .filter(|_| presets_known)
        .and_then(|c| install?.profiles.iter().find(|p| p.id == c))
        .map(|p| p.id.clone());
    let (presets, mods) = install
        .filter(|_| presets_known)
        .map(|i| presets_of(i, preset.as_deref(), runtime))
        .unwrap_or_default();
    let found = presets.iter().find(|p| Some(&p.id) == preset.as_ref());
    BuildView {
        repo: repo.to_owned(),
        name: name.to_owned(),
        id: id.to_owned(),
        runtime: runtime_name(runtime),
        loader: has_loader(runtime),
        step: step(installed, status, install),
        presets_known,
        supports: status.map(|s| s.supports.clone()).unwrap_or_default(),
        install: install.map(|i| i.id.clone()).filter(|i| is_id(i)),
        preset_name: found.map(|p| p.name.clone()),
        count: found.map_or(0, |p| p.count),
        preset,
        presets,
        mods,
        library: install
            .map(|i| i.mods.iter().map(|m| m.reference.clone()).collect())
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::vicemods_status::{parse, tests::SAMPLE};

    #[test]
    fn runtimes_from_the_program_and_the_repo() {
        assert_eq!(
            runtime_of("larpcity/larp", Path::new(r"C:\t\larp.exe")),
            "cnf-larp"
        );
        assert_eq!(
            runtime_of("x/darner", Path::new(r"C:\t\Darner.exe")),
            "darner"
        );
        assert_eq!(
            runtime_of("a/ReVIctory", Path::new(r"C:\t\victory.exe")),
            "revictory"
        );
        assert_eq!(
            runtime_of("a/VIctory-Neo", Path::new(r"C:\t\victory.exe")),
            "victory"
        );
        assert!(has_loader("cnf-larp") && !has_loader("victory"));
    }

    #[test]
    fn the_list_has_the_contract_shape() {
        let builds = [ListBuild {
            id: "larpcity_larp".into(),
            name: "larp".into(),
            runtime: "cnf-larp",
            program: r"D:\V\target\larpcity_larp\release\larp.exe".into(),
            launcher_profile: r"D:\V\target\larpcity_larp\release\launcher-profile.json".into(),
            profile: Some("p1".into()),
        }];
        let text = list_json(
            &builds,
            Some(Path::new(r"D:\GTA VI")),
            "2026-12-08T20:00:00Z",
        );
        let v: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["launcher"], "VILauncher");
        assert_eq!(v["builds"][0]["id"], "larpcity_larp");
        assert_eq!(v["builds"][0]["runtime"], "cnf-larp");
        assert_eq!(v["builds"][0]["profile"], "p1");
        assert!(v["builds"][0]["launcherProfile"]
            .as_str()
            .unwrap()
            .ends_with("launcher-profile.json"));
        let none = list_json(&[], Some(Path::new("relative")), "x");
        assert!(serde_json::from_str::<serde_json::Value>(&none).unwrap()["gameRoot"].is_null());
    }

    #[test]
    fn times_are_written_in_utc() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_796_760_000), "2026-12-08T20:00:00Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
    }

    #[test]
    fn the_profile_takes_only_allowlisted_plain_values() {
        let (data, cache) = if cfg!(windows) {
            (r"C:\V\data\x\default", r"C:\V\cache\x")
        } else {
            ("/v/data/x/default", "/v/cache/x")
        };
        let mut c = Command::new("larp");
        c.env("LARP_DATA_DIR", data)
            .env("LARP_CACHE_DIR", cache)
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_CONTROLS", "pad")
            .env("LARP_DLSS_PATH", "C:\\x\\dlss")
            .env("LARP_SKIP_INTRO", "x".repeat(65))
            .env("VICEMODS_PLAY_MODE", "clean");
        let p = profile_from(&c).expect("a profile");
        assert_eq!(p.data_dir, data);
        assert_eq!(p.cache_dir, cache);
        assert_eq!(p.shader_replace_dir, None);
        assert_eq!(
            p.env.keys().collect::<Vec<_>>(),
            ["LARP_CONTROLS", "LARP_FRAME_RATE"]
        );
        let mut relative = Command::new("larp");
        relative
            .env("LARP_DATA_DIR", "data")
            .env("LARP_CACHE_DIR", cache);
        assert!(profile_from(&relative).is_none());
    }

    #[test]
    fn the_profile_is_written_beside_the_program() {
        let dir = std::env::temp_dir().join(format!("vl-vm-profile-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("release")).unwrap();
        let mut c = Command::new("larp");
        c.env("LARP_DATA_DIR", dir.join("data"))
            .env("LARP_CACHE_DIR", dir.join("cache"))
            .env("LARP_FRAME_RATE", "40");
        let p = profile_from(&c).unwrap();
        let written = write_profile(&dir.join("release").join("larp.exe"), &p).unwrap();
        assert_eq!(written, dir.join("release").join(PROFILE_FILE));
        let v: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&written).unwrap()).unwrap();
        assert_eq!(v["schema"], 1);
        assert_eq!(v["owner"], "VILauncher");
        assert_eq!(v["env"]["LARP_FRAME_RATE"], "40");
        assert!(v["shaderReplaceDir"].is_null());
        assert!(dir.join("data").is_dir() && dir.join("cache").is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn links_are_built_only_from_checked_parts() {
        assert_eq!(
            link_text(&Link::Detect).unwrap(),
            "vicemods://games/detect?src=vilauncher"
        );
        assert_eq!(
            link_text(&Link::Install {
                mod_ref: "maksim-mods/menyoo".into(),
                version: Some("1.2.0".into()),
                profile: Some("01M9".into())
            })
            .unwrap(),
            "vicemods://install/maksim-mods/menyoo@1.2.0?profile=01M9&src=vilauncher"
        );
        assert_eq!(
            link_text(&Link::ProfileNew {
                install: "01M".into(),
                name: "Driving & fun".into()
            })
            .unwrap(),
            "vicemods://profile/new?install=01M&name=Driving+%26+fun&src=vilauncher"
        );
        assert_eq!(
            link_text(&Link::ProfileMod {
                profile: "p1".into(),
                mod_ref: "maksim-mods/menyoo".into(),
                on: false
            })
            .unwrap(),
            "vicemods://profile/p1/mod/maksim-mods/menyoo?on=false&src=vilauncher"
        );
        assert_eq!(
            link_text(&Link::ProfileImport {
                install: "01M".into()
            })
            .unwrap(),
            "vicemods://profile/import?install=01M&src=vilauncher"
        );
        for bad in [
            Link::Profile {
                profile: "../x".into(),
            },
            Link::Profile {
                profile: "a b".into(),
            },
            Link::ProfileNew {
                install: "01M".into(),
                name: " ".into(),
            },
            Link::ProfileNew {
                install: "01M".into(),
                name: "x".repeat(65),
            },
            Link::ProfileMod {
                profile: "p1".into(),
                mod_ref: "Bad/Ref".into(),
                on: true,
            },
            Link::Install {
                mod_ref: "a/b".into(),
                version: None,
                profile: None,
            },
        ] {
            assert!(link_text(&bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            play_link("larpcity_larp", Some("p1")).unwrap(),
            "vicemods://play?mode=modded&build=larpcity_larp&profile=p1&src=vilauncher"
        );
        assert!(play_link("Larp/City", None).is_err());
        assert_eq!(needs(&Link::Detect), Some("games/detect"));
        assert_eq!(
            needs(&Link::ProfileImport {
                install: "01M".into()
            }),
            Some("profile/import")
        );
        let into = Link::Install {
            mod_ref: "a/b".into(),
            version: None,
            profile: Some("p".into()),
        };
        assert_eq!(needs(&into), Some("install?profile"));
        assert_eq!(
            needs(&Link::Mod {
                mod_ref: "a/b".into()
            }),
            None
        );
    }

    #[test]
    fn a_build_steps_from_missing_to_ready() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let install = s.install_for("larpcity_larp", None);
        assert_eq!(step(false, Some(&s), install), Step::Missing);
        assert_eq!(step(true, None, None), Step::Unknown);
        assert_eq!(step(true, Some(&s), None), Step::NotLinked);
        assert_eq!(step(true, Some(&s), install), Step::Ready);
        let out = parse(br#"{"schema": 1, "auth": "signedOut", "tester": true}"#).unwrap();
        assert_eq!(step(true, Some(&out), None), Step::SignedOut);
        let no_tester = parse(br#"{"schema": 1, "auth": "signedIn"}"#).unwrap();
        assert_eq!(step(true, Some(&no_tester), None), Step::SignedOut);
    }

    #[test]
    fn a_build_shows_its_preset_only_when_the_app_lists_it() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let exe = Path::new(r"D:\VILauncher\target\larpcity_larp\release\larp.exe");
        let view = |chosen, status| {
            build_view(
                "larpcity/larp",
                "larp",
                "larpcity_larp",
                exe,
                chosen,
                true,
                status,
            )
        };
        let v = view(Some("p1"), Some(&s));
        assert_eq!(
            (v.preset.as_deref(), v.preset_name.as_deref()),
            (Some("p1"), Some("Driving"))
        );
        assert_eq!(
            (v.count, v.step, v.loader, v.runtime),
            (1, Step::Ready, true, "larp")
        );
        assert_eq!(v.install.as_deref(), Some("01M"));
        assert_eq!(v.library, ["maksim-mods/menyoo"]);
        // A preset deleted in the app, or none chosen: clean Play.
        assert_eq!(view(Some("gone"), Some(&s)).preset, None);
        assert_eq!(view(None, Some(&s)).preset, None);
        // An older app (no `profile` in supports, or no status file): no presets at all.
        let old = parse(br#"{"schema": 1, "auth": "signedIn", "tester": true}"#).unwrap();
        let v = view(Some("p1"), Some(&old));
        assert!(!v.presets_known && v.preset.is_none() && v.presets.is_empty());
        assert_eq!(view(Some("p1"), None).step, Step::Unknown);
    }

    #[test]
    fn a_preset_says_which_mods_load_on_the_build() {
        let s = parse(SAMPLE.as_bytes()).unwrap();
        let install = s.install_for("larpcity_larp", None).unwrap();
        let (presets, mods) = presets_of(install, Some("p1"), "cnf-larp");
        assert_eq!(presets[0].name, "Driving");
        assert_eq!(presets[0].count, 1);
        assert!(mods[0].works);
        let (_, mods) = presets_of(install, Some("p1"), "darner");
        assert!(!mods[0].works);
        let (_, none) = presets_of(install, None, "cnf-larp");
        assert!(none.is_empty());
    }
}
