// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's side of the contract with Vice Mods VI and vm6's loaders (schema 1).
//!
//! - §1 [`write_list`]: `%APPDATA%\LeonidaMP\vicemods.json`, the builds installed here, so
//!   Vice Mods VI finds them without the player picking a program. Rewritten atomically when
//!   the list changes (a build installed, updated or removed, the game folder or a preset
//!   changed), and only while Vice Mods VI is installed.
//! - §2 [`write_profile`]: `launcher-profile.json` beside `larp.exe`, the save and cache folders
//!   and the player's larp options, so a modded start through Vice Mods VI uses the launcher's
//!   saves. Written before every modded Play and on install or update.
//! - §3 [`Link`]: the `vicemods://` links the launcher sends, built only from checked parts.
//! - §4 [`BuildState`]: what the status file (vicemods_status.rs) says about one build.
//!
//! The contract still names the launcher by its earlier name, LeonidaMP: the list's folder and
//! `launcher`, the profile's `owner`, the links' `src=leonidamp` and the status file's
//! `leonidampBuild(s)`. Vice Mods VI reads and writes those; they change only together with it.
//!
//! Revision 2: a preset is a Vice Mods VI profile; the launcher keeps only which one each build
//! plays with (`Saved::vicemods_presets`) and never a mod list of its own.

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::mods::vicemods_status::{Install, Status};

/// The schema written and read.
const SCHEMA: u32 = 1;
/// The launcher profile's largest size, as the bootstrap reads it.
const PROFILE_LIMIT: usize = 64 * 1024;
/// The longest value, id or preset name the app takes, in characters.
const VALUE_MAX_CHARS: usize = 64;
/// Seconds the registry's answer on whether the app is installed is kept.
const INSTALLED_CHECK_SECS: u64 = 5;
/// How many folders, the program's own included, may hold the package's settings files.
const SETTINGS_SEARCH_FOLDERS: usize = 3;
/// How many folders, the program's own included, are looked at for a `bin` folder.
const BIN_SEARCH_FOLDERS: usize = 2;
/// The larp options a launcher profile carries (§2; vm6's `ENV_KEYS`, uppercase). Left out:
/// `LARP_PROMPTS` and `LARP_DS_TRIGGERS`, which Vice Mods VI's package options always set.
pub(crate) const PROFILE_ENV: &[&str] = &[
    "LARP_FRAME_RATE",
    "LARP_CONTROLS",
    "LARP_MOUSE_CAMERA",
    "LARP_KEYBOARD_DRIVING",
    "LARP_VEHICLE_AUTO_CENTER",
    "LARP_DLSS_PRESET",
    "LARP_FSR_AUTO_EXPOSURE",
    "LARP_PIPELINE_WAIT_MS",
    "LARP_STREAM_BUDGET",
    "LARP_CONSOLE",
    "LARP_SKIP_INTRO",
];
pub(crate) const PROFILE_FILE: &str = "launcher-profile.json";

// --- Runtimes -------------------------------------------------------------------------------

/// The runtime a build is, as the contract names it: `cnf-larp`, `revictory`, `vodka` or
/// `victory`. VODKA is a larp fork with its own loader (`vicemods/vodka`), so it is
/// told apart from larp by its program's name before larp's checks.
pub(crate) fn runtime_of(repo: &str, program: &Path) -> &'static str {
    let stem = program
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if stem == "vodka" || stem == "vodka-launcher" {
        "vodka"
    } else if crate::play::profile::for_program(program).is_some_and(|profile| profile.id == "larp")
        || stem == "larp"
        || stem == "larp-nerr"
    {
        "cnf-larp"
    } else if repo.to_ascii_lowercase().contains("revictory") {
        "revictory"
    } else {
        "victory"
    }
}

/// Whether a Vice Mods VI loader starts this runtime (vm6-mod's `mod-loaders/`).
pub(crate) fn has_loader(runtime: &str) -> bool {
    matches!(runtime, "cnf-larp" | "revictory" | "vodka")
}

/// The runtime's name in the window ("Not for VIctory").
pub(crate) fn runtime_name(runtime: &str) -> &'static str {
    match runtime {
        "cnf-larp" => "larp",
        "vodka" => "VODKA",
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
        launcher: "LeonidaMP",
        launcher_version: env!("CARGO_PKG_VERSION"),
        updated_at: updated_at.to_owned(),
        game_root: game_root
            .filter(|root| root.is_absolute())
            .map(|root| root.display().to_string()),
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

/// The folder Vice Mods VI looks in for the list: the launcher's settings folder under its
/// earlier name (see the module notes).
const LIST_FOLDER: &str = "LeonidaMP";

/// The list's path: `%APPDATA%\LeonidaMP\vicemods.json`, where Vice Mods VI reads it.
pub(crate) fn list_path() -> PathBuf {
    crate::core::brand::roaming_base()
        .join(LIST_FOLDER)
        .join("vicemods.json")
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
        .map_or(0, |since_epoch| since_epoch.as_secs());
    utc(secs)
}

// The numbers of Howard Hinnant's civil-from-days (howardhinnant.github.io/date_algorithms.html),
// whose years start on 1 March so that February, with the leap day, comes last.
/// Seconds in a day.
const SECS_PER_DAY: u64 = 86_400;
/// Seconds in an hour.
const SECS_PER_HOUR: u64 = 3600;
/// Seconds in a minute.
const SECS_PER_MINUTE: u64 = 60;
/// Minutes in an hour.
const MINUTES_PER_HOUR: u64 = 60;
/// Days from 0000-03-01, the algorithm's day 0, to 1970-01-01.
const DAYS_TO_UNIX_EPOCH: i64 = 719_468;
/// Days in an era: 400 Gregorian years, after which the calendar repeats.
const DAYS_PER_ERA: i64 = 146_097;
/// Years in an era.
const YEARS_PER_ERA: i64 = 400;
/// Days in a year without a leap day.
const DAYS_PER_YEAR: i64 = 365;
/// Days in four years without a leap day.
const DAYS_PER_FOUR_YEARS: i64 = 1460;
/// Days in a century whose hundredth year has no leap day.
const DAYS_PER_CENTURY: i64 = 36_524;
/// Every fourth year has a leap day...
const LEAP_YEAR_EVERY: i64 = 4;
/// ...except every hundredth (the era's 400th has one again).
const CENTURY_YEARS: i64 = 100;
/// Days in five months from March (March to July, and August to December): the month formula's
/// cycle.
const DAYS_PER_FIVE_MONTHS: i64 = 153;
/// Months in that cycle.
const FIVE_MONTHS: i64 = 5;
/// The month formula's rounding term.
const MONTH_ROUNDING: i64 = 2;
/// Months from March to December: a later month is in the next calendar year.
const MONTHS_MARCH_TO_DECEMBER: i64 = 10;
/// March, the algorithm's first month, in the calendar.
const MARCH: i64 = 3;
/// Months in a year.
const MONTHS_PER_YEAR: i64 = 12;
/// February, the last month of the algorithm's year.
const FEBRUARY: i64 = 2;

fn utc(secs: u64) -> String {
    let days = (secs / SECS_PER_DAY) as i64;
    let rest = secs % SECS_PER_DAY;
    let shifted = days + DAYS_TO_UNIX_EPOCH;
    let era = shifted.div_euclid(DAYS_PER_ERA);
    let day_of_era = shifted.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / DAYS_PER_FOUR_YEARS
        + day_of_era / DAYS_PER_CENTURY
        - day_of_era / (DAYS_PER_ERA - 1))
        / DAYS_PER_YEAR;
    let day_of_year = day_of_era
        - (DAYS_PER_YEAR * year_of_era + year_of_era / LEAP_YEAR_EVERY
            - year_of_era / CENTURY_YEARS);
    let month_from_march = (FIVE_MONTHS * day_of_year + MONTH_ROUNDING) / DAYS_PER_FIVE_MONTHS;
    let day =
        day_of_year - (DAYS_PER_FIVE_MONTHS * month_from_march + MONTH_ROUNDING) / FIVE_MONTHS + 1;
    let month = if month_from_march < MONTHS_MARCH_TO_DECEMBER {
        month_from_march + MARCH
    } else {
        month_from_march + MARCH - MONTHS_PER_YEAR
    };
    let year = year_of_era + era * YEARS_PER_ERA + i64::from(month <= FEBRUARY);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / SECS_PER_HOUR,
        rest / SECS_PER_MINUTE % MINUTES_PER_HOUR,
        rest % SECS_PER_MINUTE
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

/// The first printable ASCII character (space).
const PRINTABLE_FIRST: u8 = 0x20;
/// DEL, the first ASCII character after the printable ones.
const PRINTABLE_END: u8 = 0x7f;

/// A value the bootstrap takes: 1 to 64 printable ASCII characters. An empty value is left
/// out, never written.
fn plain_value(value: &str) -> bool {
    (1..=VALUE_MAX_CHARS).contains(&value.len())
        && value
            .bytes()
            .all(|byte| (PRINTABLE_FIRST..PRINTABLE_END).contains(&byte))
}

/// Why modded Play keeps its own saves: a folder the profile would name goes through a
/// reparse point (the bootstrap refuses the whole file then).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum OwnSaves {
    /// In OneDrive (its folders are cloud reparse points).
    OneDrive,
    /// Through a junction, symbolic link or other reparse point.
    Link,
}

/// Whether `path` or a folder above it is a reparse point, as `reparse` answers for each
/// (vm6's bootstrap checks every ancestor). OneDrive is named as such: by its folder's name
/// or by the folders Windows names in `OneDrive*`.
pub(crate) fn redirection(
    path: &Path,
    onedrive_roots: &[PathBuf],
    reparse: impl Fn(&Path) -> bool,
) -> Option<OwnSaves> {
    let mut found = None;
    for part in path.ancestors() {
        let named = part
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| {
                let name = name.to_ascii_lowercase();
                name == "onedrive" || name.starts_with("onedrive - ")
            });
        if named
            || onedrive_roots
                .iter()
                .any(|root| !root.as_os_str().is_empty() && part == root)
        {
            return Some(OwnSaves::OneDrive);
        }
        if found.is_none() && reparse(part) {
            found = Some(OwnSaves::Link);
        }
    }
    found
}

/// [`redirection`] on this PC: the file system's own answer for each folder.
pub(crate) fn redirection_here(path: &Path) -> Option<OwnSaves> {
    let roots: Vec<PathBuf> = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"]
        .iter()
        .filter_map(std::env::var_os)
        .map(PathBuf::from)
        .collect();
    redirection(path, &roots, |part| {
        std::fs::symlink_metadata(part).is_ok_and(|meta| {
            meta.file_type().is_symlink() || crate::platform::is_reparse_point(&meta)
        })
    })
}

/// A folder's exact long form, as the bootstrap compares it: made when missing, resolved
/// (no `.`, `..`, 8.3 short names, subst or mapped drive letters) and without `\\?\`.
pub(crate) fn long_form(folder: &Path) -> Result<PathBuf, String> {
    std::fs::create_dir_all(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    let canonical =
        std::fs::canonicalize(folder).map_err(|error| format!("{}: {error}", folder.display()))?;
    Ok(plain_spelling(&canonical))
}

/// `\\?\C:\x` as `C:\x`, `\\?\UNC\s\x` as `\\s\x`.
fn plain_spelling(path: &Path) -> PathBuf {
    let text = path.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\UNC\") {
        PathBuf::from(format!(r"\\{rest}"))
    } else if let Some(rest) = text.strip_prefix(r"\\?\") {
        PathBuf::from(rest)
    } else {
        path.to_path_buf()
    }
}

/// The folder vm6's bootstrap reads the profile from (its `Layout::detect` root): the
/// nearest of the program's folder and the two above it holding the package's settings
/// files, else the folder above a `bin` (`bin\larp.exe`, `bin\x64\larp.exe`), else the
/// program's own folder.
pub(crate) fn profile_root(program: &Path) -> Option<PathBuf> {
    let program = std::fs::canonicalize(program).ok()?;
    let runtime = program.parent()?;
    let configured = |dir: &Path| {
        [
            "options.ini",
            "game-dir.txt",
            "BUILD.txt",
            "series-x.cmd",
            "bindings.ini",
            "controls.example.ini",
        ]
        .iter()
        .any(|name| dir.join(name).is_file())
    };
    let bin = |dir: &Path| {
        dir.file_name()
            .is_some_and(|name| name.eq_ignore_ascii_case("bin"))
    };
    let root = runtime
        .ancestors()
        .take(SETTINGS_SEARCH_FOLDERS)
        .find(|dir| configured(dir))
        .unwrap_or_else(|| {
            runtime
                .ancestors()
                .take(BIN_SEARCH_FOLDERS)
                .find(|dir| bin(dir))
                .and_then(Path::parent)
                .unwrap_or(runtime)
        });
    Some(plain_spelling(root))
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
        let (Some(key), Some(value)) = (key.to_str(), value.and_then(|text| text.to_str())) else {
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
    let absolute = |path: &String| Path::new(path).is_absolute();
    let (data, cache) = (data.filter(absolute)?, cache.filter(absolute)?);
    Some(LauncherProfile {
        schema: SCHEMA,
        owner: "LeonidaMP",
        data_dir: data,
        cache_dir: cache,
        shader_replace_dir: replace.filter(absolute),
        env,
    })
}

/// What [`write_profile`] did.
#[derive(Debug, PartialEq)]
pub(crate) enum Written {
    /// The file, at the bootstrap's root.
    At(PathBuf),
    /// Not written: a folder goes through a reparse point, which makes the bootstrap refuse
    /// the whole file. Modded Play keeps its own saves.
    Refused(OwnSaves),
}

/// Writes the launcher profile at the root vm6's bootstrap reads ([`profile_root`]), and
/// only there. Its folders are made first and written in their exact long form (the
/// bootstrap refuses a missing folder or another spelling); a shader folder that is not there
/// is left out rather than refusing the file.
pub(crate) fn write_profile(program: &Path, profile: &LauncherProfile) -> Result<Written, String> {
    write_profile_checked(program, profile, redirection_here)
}

fn write_profile_checked(
    program: &Path,
    profile: &LauncherProfile,
    redirected: impl Fn(&Path) -> Option<OwnSaves>,
) -> Result<Written, String> {
    let dir = profile_root(program).ok_or_else(|| "the program is not there".to_owned())?;
    let mut profile = LauncherProfile {
        schema: profile.schema,
        owner: profile.owner,
        data_dir: long_form(Path::new(&profile.data_dir))?
            .display()
            .to_string(),
        cache_dir: long_form(Path::new(&profile.cache_dir))?
            .display()
            .to_string(),
        shader_replace_dir: profile
            .shader_replace_dir
            .as_deref()
            .map(Path::new)
            .filter(|path| path.is_dir())
            .and_then(|path| std::fs::canonicalize(path).ok())
            .map(|path| plain_spelling(&path).display().to_string()),
        env: profile.env.clone(),
    };
    profile.env.retain(|key, value| {
        PROFILE_ENV.contains(&key.as_str())
            && key.bytes().all(|byte| !byte.is_ascii_lowercase())
            && plain_value(value)
    });
    let folders = [
        Some(&profile.data_dir),
        Some(&profile.cache_dir),
        profile.shader_replace_dir.as_ref(),
    ];
    if let Some(why) = folders
        .into_iter()
        .flatten()
        .find_map(|folder| redirected(Path::new(folder)))
    {
        return Ok(Written::Refused(why));
    }
    let text = serde_json::to_string_pretty(&profile).map_err(|error| error.to_string())?;
    if text.len() > PROFILE_LIMIT {
        return Err("the launcher profile is larger than 64 KiB".into());
    }
    let path = dir.join(PROFILE_FILE);
    write_atomic(&path, &text).map_err(|error| format!("{}: {error}", path.display()))?;
    Ok(Written::At(path))
}

// --- §3 links -------------------------------------------------------------------------------

/// A profile's or an install's id in Vice Mods VI: 1 to 64 letters, digits, `-` and `_`.
pub(crate) fn is_id(text: &str) -> bool {
    (1..=VALUE_MAX_CHARS).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

/// A build's id (§1): `[a-z0-9_.-]{1,64}`.
pub(crate) fn is_build_id(text: &str) -> bool {
    (1..=VALUE_MAX_CHARS).contains(&text.len())
        && text.bytes().all(|byte| {
            byte.is_ascii_lowercase() || byte.is_ascii_digit() || b"_.-".contains(&byte)
        })
}

fn encode(text: &str) -> String {
    url::form_urlencoded::byte_serialize(text.as_bytes()).collect()
}

/// A link the window asks the launcher to send.
#[derive(Clone, Debug, PartialEq, serde::Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Link {
    /// Game installs, with detection (ROME VI's list included).
    Detect,
    /// A profile in the app (Edit in Vice Mods VI).
    Profile { profile: String },
    /// A new profile for an install.
    ProfileNew { install: String, name: String },
}

/// The `vicemods://` text of `link`, or Err for anything the app would refuse.
pub(crate) fn link_text(link: &Link) -> Result<String, String> {
    let bad = || msg_str!("Vice Mods VI would not take this link.").to_owned();
    let id = |text: &str| is_id(text).then(|| text.to_owned()).ok_or_else(bad);
    Ok(match link {
        Link::Detect => "vicemods://games/detect?src=leonidamp".to_owned(),
        Link::Profile { profile } => format!("vicemods://profile/{}?src=leonidamp", id(profile)?),
        Link::ProfileNew { install, name } => {
            let name = name.trim();
            if name.is_empty()
                || name.chars().count() > VALUE_MAX_CHARS
                || name.chars().any(char::is_control)
            {
                return Err(bad());
            }
            format!(
                "vicemods://profile/new?install={}&name={}&src=leonidamp",
                id(install)?,
                encode(name)
            )
        }
    })
}

/// The modded Play link (§3): `build` resolved by the app through vicemods.json.
pub(crate) fn play_link(build: &str, profile: Option<&str>) -> Result<String, String> {
    if !is_build_id(build) || profile.is_some_and(|preset| !is_id(preset)) {
        return Err(msg_str!("Vice Mods VI would not take this link.").to_owned());
    }
    let mut link = format!("vicemods://play?mode=modded&build={build}");
    if let Some(preset) = profile {
        link.push_str(&format!("&profile={preset}"));
    }
    link.push_str("&src=leonidamp");
    Ok(link)
}

/// The link a feature needs in `supports`: an older app takes none of these.
pub(crate) fn needs(link: &Link) -> &'static str {
    match link {
        Link::Detect => "games/detect",
        Link::Profile { .. } => "profile",
        Link::ProfileNew { .. } => "profile/new",
    }
}

/// Sends a link to the app (its `vicemods://` scheme).
pub(crate) fn send(text: &str) -> Result<(), String> {
    if !crate::mods::vice_mods::detect().scheme {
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
    /// Installed, no session. The closed-alpha `tester` role is not asked for: the catalog is
    /// public, and the app deploys and plays for any signed-in account.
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
        (true, Some(known)) if !known.signed_in() => Step::SignedOut,
        (true, Some(_)) if install.is_none() => Step::NotLinked,
        _ => Step::Ready,
    }
}

/// A mod of a preset, for the window.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct PresetMod {
    #[serde(rename = "ref")]
    pub reference: String,
    /// The app's name for it, or its slug.
    pub name: String,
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
    /// All its mods, on and off, for the Mods tab's preset page (read only).
    pub mods: Vec<PresetMod>,
}

/// Whether a mod's `loaders` load on `runtime`; an empty list (an app that did not say) does.
pub(crate) fn works_on(loaders: &[String], runtime: &str) -> bool {
    loaders.is_empty()
        || loaders
            .iter()
            .any(|loader| loader == runtime || loader == "vm6-native-v1")
}

/// The presets of `install`, and the mods of `preset` with whether each loads on `runtime`.
pub(crate) fn presets_of(
    install: &Install,
    preset: Option<&str>,
    runtime: &str,
) -> (Vec<PresetView>, Vec<PresetMod>) {
    let mods_of = |profile: &crate::mods::vicemods_status::Profile| -> Vec<PresetMod> {
        profile
            .mods
            .iter()
            .map(|one| PresetMod {
                reference: one.reference.clone(),
                name: one
                    .name
                    .clone()
                    .filter(|name| !name.trim().is_empty())
                    .unwrap_or_else(|| {
                        one.reference
                            .rsplit('/')
                            .next()
                            .unwrap_or_default()
                            .to_owned()
                    }),
                version: one.version.clone(),
                on: one.on,
                works: works_on(&one.loaders, runtime),
            })
            .collect()
    };
    let presets = install
        .profiles
        .iter()
        .map(|profile| PresetView {
            id: profile.id.clone(),
            name: profile.name.clone(),
            count: profile.mods.iter().filter(|one| one.on).count(),
            mods: mods_of(profile),
        })
        .collect();
    let mods = preset
        .and_then(|id| install.profiles.iter().find(|profile| profile.id == id))
        .map(mods_of)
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
        if at.elapsed() < Duration::from_secs(INSTALLED_CHECK_SECS) {
            return installed;
        }
    }
    let installed = crate::mods::vice_mods::detect().installed;
    *last = Some((Instant::now(), installed));
    installed
}

/// The folder *Open mods folder* opens for a build set up in Vice Mods VI: the mod loader's module
/// folder or the mods folder when the app says them, else its game folder. Files added there by
/// hand load with every preset; the app never deletes them.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct ModsFolder {
    pub path: String,
    /// `loader`, `mods` or `game`: the window names the button after it.
    pub kind: &'static str,
}

fn mods_folder(install: &Install) -> Option<ModsFolder> {
    let some = |folder: &Option<String>| folder.clone().filter(|path| !path.trim().is_empty());
    let folders = &install.folders;
    some(&folders.launcher)
        .map(|path| ModsFolder {
            path,
            kind: "loader",
        })
        .or_else(|| some(&folders.mods).map(|path| ModsFolder { path, kind: "mods" }))
        .or_else(|| {
            some(&folders.game)
                .or_else(|| some(&install.root))
                .map(|path| ModsFolder { path, kind: "game" })
        })
}

/// Something in Vice Mods VI that stops a set-up build playing with its preset. The window says
/// it the way it says a build's own problems: a mark by the name and one way out.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum Problem {
    /// The game folder Vice Mods VI has for the build is gone (renamed, moved, a drive away).
    FolderMissing { folder: String },
    /// Vice Mods VI's install for the build has no mod loader anymore.
    NoLoader,
    /// Vice Mods VI still starts the build from a program that is gone: the launcher moved it
    /// and the app hasn't followed yet.
    Moved,
    /// The preset the player chose is gone from Vice Mods VI, so Play is clean until another one
    /// is chosen.
    PresetGone,
}

/// The first [`Problem`] of a build set up in Vice Mods VI (`install`), most blocking first.
/// `chosen` is the player's preset, `found` whether the app still lists it; `exists` asks the
/// disk (a parameter for the tests).
fn problem(
    install: &Install,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    found: bool,
    presets_known: bool,
    exists: &dyn Fn(&Path) -> bool,
) -> Option<Problem> {
    if let Some(root) = install.root.as_deref().filter(|root| !root.is_empty()) {
        if !exists(Path::new(root)) {
            return Some(Problem::FolderMissing {
                folder: root.to_owned(),
            });
        }
    }
    if install.method.is_none() {
        return Some(Problem::NoLoader);
    }
    // Only for the build the install starts now, and only when its old program is gone: a
    // different path alone is a move the app follows at its next look.
    let same = |written: &str, path: &Path| {
        let norm = |text: &str| {
            text.replace('/', "\\")
                .trim_end_matches('\\')
                .to_lowercase()
        };
        norm(written) == norm(&path.to_string_lossy())
    };
    if install.romevi_build.as_deref() == Some(id) {
        if let Some(old) = install.program.as_deref().filter(|path| !path.is_empty()) {
            if !same(old, program) && !exists(Path::new(old)) {
                return Some(Problem::Moved);
            }
        }
    }
    if chosen.is_some() && presets_known && !found {
        return Some(Problem::PresetGone);
    }
    None
}

/// One installed build on the Mods tab and its Overview's Mods row.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct BuildView {
    pub repo: String,
    pub name: String,
    /// The build's id in vicemods.json.
    pub id: String,
    /// Its runtime's name in the window (larp, ReVIctory, …).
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
    /// Modded Play keeps its own saves: the launcher's save or cache folder is somewhere
    /// vm6's loader refuses (OneDrive, a junction), so no launcher profile is written.
    pub own_saves: Option<OwnSaves>,
    /// What in Vice Mods VI is in the way of playing it with its preset, if anything.
    pub problem: Option<Problem>,
    /// The folder to add mods by hand (*Open mods folder*), for a build set up there.
    pub folder: Option<ModsFolder>,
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
    build_view_with(
        repo,
        name,
        id,
        program,
        chosen,
        installed,
        status,
        &|path| path.exists(),
    )
}

#[allow(clippy::too_many_arguments)]
fn build_view_with(
    repo: &str,
    name: &str,
    id: &str,
    program: &Path,
    chosen: Option<&str>,
    installed: bool,
    status: Option<&Status>,
    exists: &dyn Fn(&Path) -> bool,
) -> BuildView {
    let runtime = runtime_of(repo, program);
    let install = status.and_then(|known| known.linked(id));
    let presets_known = status.is_some_and(|known| known.supports("profile"));
    let preset = chosen
        .filter(|_| presets_known)
        .and_then(|wanted| {
            install?
                .profiles
                .iter()
                .find(|profile| profile.id == wanted)
        })
        .map(|profile| profile.id.clone());
    let (presets, mods) = install
        .filter(|_| presets_known)
        .map(|linked| presets_of(linked, preset.as_deref(), runtime))
        .unwrap_or_default();
    let found = presets
        .iter()
        .find(|view| Some(&view.id) == preset.as_ref());
    let step = step(installed, status, install);
    let problem = install
        .filter(|_| step == Step::Ready && has_loader(runtime))
        .and_then(|linked| {
            problem(
                linked,
                id,
                program,
                chosen,
                preset.is_some(),
                presets_known,
                exists,
            )
        });
    BuildView {
        repo: repo.to_owned(),
        name: name.to_owned(),
        id: id.to_owned(),
        runtime: runtime_name(runtime),
        loader: has_loader(runtime),
        step,
        presets_known,
        supports: status
            .map(|known| known.supports.clone())
            .unwrap_or_default(),
        install: install
            .map(|linked| linked.id.clone())
            .filter(|id| is_id(id)),
        preset_name: found.map(|view| view.name.clone()),
        count: found.map_or(0, |view| view.count),
        preset,
        presets,
        mods,
        own_saves: None,
        problem,
        folder: install
            .filter(|_| step == Step::Ready && has_loader(runtime))
            .and_then(mods_folder),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::mods::vicemods_status::{parse, tests::SAMPLE};

    #[test]
    fn runtimes_from_the_program_and_the_repo() {
        assert_eq!(
            runtime_of("larpcity/larp", Path::new("C:/t/larp.exe")),
            "cnf-larp"
        );
        assert_eq!(
            runtime_of("a/ReVIctory", Path::new("C:/t/victory.exe")),
            "revictory"
        );
        assert_eq!(
            runtime_of("a/VIctory-Neo", Path::new("C:/t/victory.exe")),
            "victory"
        );
        assert!(has_loader("cnf-larp") && !has_loader("victory"));
        // VODKA reads LARP_DATA_DIR like larp, but has its own loader.
        assert_eq!(
            runtime_of("skuza-oss/vodka", Path::new("D:/t/vodka/vodka.exe")),
            "vodka"
        );
        assert!(has_loader("vodka"));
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
        let json: serde_json::Value = serde_json::from_str(&text).unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["launcher"], "LeonidaMP");
        assert_eq!(json["builds"][0]["id"], "larpcity_larp");
        assert_eq!(json["builds"][0]["runtime"], "cnf-larp");
        assert_eq!(json["builds"][0]["profile"], "p1");
        assert!(json["builds"][0]["launcherProfile"]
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
        let mut command = Command::new("larp");
        command
            .env("LARP_DATA_DIR", data)
            .env("LARP_CACHE_DIR", cache)
            .env("LARP_FRAME_RATE", "60")
            .env("LARP_CONTROLS", "pad")
            .env("LARP_DLSS_PATH", "C:\\x\\dlss")
            .env("LARP_SKIP_INTRO", "x".repeat(65))
            .env("LARP_CONSOLE", "")
            .env("LARP_PROMPTS", "ps")
            .env("VICEMODS_PLAY_MODE", "clean");
        let profile = profile_from(&command).expect("a profile");
        assert_eq!(profile.data_dir, data);
        assert_eq!(profile.cache_dir, cache);
        assert_eq!(profile.shader_replace_dir, None);
        assert_eq!(
            profile.env.keys().collect::<Vec<_>>(),
            ["LARP_CONTROLS", "LARP_FRAME_RATE"]
        );
        let mut relative = Command::new("larp");
        relative
            .env("LARP_DATA_DIR", "data")
            .env("LARP_CACHE_DIR", cache);
        assert!(profile_from(&relative).is_none());
    }

    /// A fresh folder for a test, in its long form.
    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("vl-vm-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        plain_spelling(&std::fs::canonicalize(&dir).unwrap())
    }

    fn program_at(dir: &Path, relative: &str) -> PathBuf {
        let exe = dir.join(relative);
        std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
        std::fs::write(&exe, b"MZ").unwrap();
        exe
    }

    #[test]
    fn the_profile_goes_where_the_loader_reads_it() {
        let dir = scratch("root");
        // Flat: beside larp.exe.
        let flat = program_at(&dir, "flat/larp.exe");
        assert_eq!(profile_root(&flat).unwrap(), dir.join("flat"));
        // bin\ and bin\x64\: the package root above them.
        let bin = program_at(&dir, "binpkg/bin/larp.exe");
        assert_eq!(profile_root(&bin).unwrap(), dir.join("binpkg"));
        let x64 = program_at(&dir, "x64pkg/bin/x64/larp.exe");
        assert_eq!(profile_root(&x64).unwrap(), dir.join("x64pkg"));
        // The package's settings files win, up to two folders above the program.
        let configured = program_at(&dir, "cfgpkg/runtime/release/larp.exe");
        std::fs::write(dir.join("cfgpkg/options.ini"), "").unwrap();
        assert_eq!(profile_root(&configured).unwrap(), dir.join("cfgpkg"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_profile_is_written_once_at_the_root_in_long_form() {
        let dir = scratch("profile");
        let exe = program_at(&dir, "pkg/bin/x64/larp.exe");
        let mut command = Command::new("larp");
        // A `..` in the folder the launch names: written resolved.
        command
            .env("LARP_DATA_DIR", dir.join("pkg").join("..").join("data"))
            .env("LARP_CACHE_DIR", dir.join("cache"))
            .env("LARP_SHADER_REPLACE", dir.join("not-there"))
            .env("LARP_FRAME_RATE", "40")
            .env("LARP_CONTROLS", "");
        let profile = profile_from(&command).unwrap();
        let written = write_profile_checked(&exe, &profile, |_| None).unwrap();
        assert_eq!(written, Written::At(dir.join("pkg").join(PROFILE_FILE)));
        assert!(!dir.join("pkg/bin/x64").join(PROFILE_FILE).exists());
        assert!(!dir.join("pkg/bin").join(PROFILE_FILE).exists());
        let json: serde_json::Value = serde_json::from_str(
            &std::fs::read_to_string(dir.join("pkg").join(PROFILE_FILE)).unwrap(),
        )
        .unwrap();
        assert_eq!(json["schema"], 1);
        assert_eq!(json["owner"], "LeonidaMP");
        assert_eq!(json["dataDir"], dir.join("data").display().to_string());
        assert!(!json["dataDir"].as_str().unwrap().starts_with(r"\?\"));
        assert_eq!(json["cacheDir"], dir.join("cache").display().to_string());
        assert!(json["shaderReplaceDir"].is_null());
        // Only uppercase keys with a value; an empty one is left out.
        let env = json["env"].as_object().unwrap();
        assert_eq!(env.keys().collect::<Vec<_>>(), ["LARP_FRAME_RATE"]);
        assert!(env
            .values()
            .all(|value| !value.as_str().unwrap().is_empty()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_folder_through_onedrive_or_a_link_is_never_written() {
        let dir = scratch("refused");
        let exe = program_at(&dir, "release/larp.exe");
        let mut command = Command::new("larp");
        command
            .env("LARP_DATA_DIR", dir.join("data"))
            .env("LARP_CACHE_DIR", dir.join("cache"));
        let profile = profile_from(&command).unwrap();
        let written = write_profile_checked(&exe, &profile, |_| Some(OwnSaves::OneDrive)).unwrap();
        assert_eq!(written, Written::Refused(OwnSaves::OneDrive));
        assert!(!dir.join("release").join(PROFILE_FILE).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_path_check_finds_onedrive_and_reparse_points() {
        let none = |_: &Path| false;
        let base = Path::new("/home/p/romevi/data/x");
        assert_eq!(redirection(base, &[], none), None);
        assert_eq!(
            redirection(Path::new("/home/p/OneDrive/romevi/data"), &[], none),
            Some(OwnSaves::OneDrive)
        );
        assert_eq!(
            redirection(Path::new("/home/p/OneDrive - Contoso/romevi"), &[], none),
            Some(OwnSaves::OneDrive)
        );
        assert_eq!(
            redirection(
                Path::new("/home/p/Docs/romevi"),
                &[PathBuf::from("/home/p/Docs")],
                none
            ),
            Some(OwnSaves::OneDrive)
        );
        // A junction anywhere above the folder.
        let junction = |path: &Path| path == Path::new("/home/p/romevi");
        assert_eq!(redirection(base, &[], junction), Some(OwnSaves::Link));
        assert_eq!(redirection(base, &[PathBuf::new()], none), None);
    }

    #[test]
    fn links_are_built_only_from_checked_parts() {
        assert_eq!(
            link_text(&Link::Detect).unwrap(),
            "vicemods://games/detect?src=leonidamp"
        );
        assert_eq!(
            link_text(&Link::ProfileNew {
                install: "01M".into(),
                name: "Driving & fun".into()
            })
            .unwrap(),
            "vicemods://profile/new?install=01M&name=Driving+%26+fun&src=leonidamp"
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
        ] {
            assert!(link_text(&bad).is_err(), "{bad:?}");
        }
        assert_eq!(
            play_link("larpcity_larp", Some("p1")).unwrap(),
            "vicemods://play?mode=modded&build=larpcity_larp&profile=p1&src=leonidamp"
        );
        assert!(play_link("Larp/City", None).is_err());
        assert_eq!(needs(&Link::Detect), "games/detect");
        assert_eq!(
            needs(&Link::Profile {
                profile: "p1".into()
            }),
            "profile"
        );
        assert_eq!(
            link_text(&Link::Profile {
                profile: "p1".into()
            })
            .unwrap(),
            "vicemods://profile/p1?src=leonidamp"
        );
    }

    #[test]
    fn a_build_steps_from_missing_to_ready() {
        let status = parse(SAMPLE.as_bytes()).unwrap();
        let install = status.linked("larpcity_larp");
        assert_eq!(step(false, Some(&status), install), Step::Missing);
        assert_eq!(step(true, None, None), Step::Unknown);
        assert_eq!(step(true, Some(&status), None), Step::NotLinked);
        assert_eq!(step(true, Some(&status), install), Step::Ready);
        let out = parse(br#"{"schema": 1, "auth": "signedOut", "tester": true}"#).unwrap();
        assert_eq!(step(true, Some(&out), None), Step::SignedOut);
        // Signed in without the closed-alpha tester role: signed in all the same.
        let no_tester = parse(br#"{"schema": 1, "auth": "signedIn", "tester": false}"#).unwrap();
        assert_eq!(step(true, Some(&no_tester), None), Step::NotLinked);
    }

    #[test]
    fn the_mods_folder_is_the_loaders_then_mods_then_the_game_folder() {
        let status = parse(SAMPLE.as_bytes()).unwrap();
        let mut install = status.installs[0].clone();
        // An app that names no folders: the game folder it has.
        assert_eq!(
            mods_folder(&install),
            Some(ModsFolder {
                path: "D:\\GTA VI".into(),
                kind: "game"
            })
        );
        install.folders.mods = Some("D:\\GTA VI\\mods".into());
        assert_eq!(
            mods_folder(&install).map(|folder| folder.kind),
            Some("mods")
        );
        install.folders.launcher = Some("D:\\larp\\plugins".into());
        assert_eq!(
            mods_folder(&install),
            Some(ModsFolder {
                path: "D:\\larp\\plugins".into(),
                kind: "loader"
            })
        );
        // Blank entries don't count; nothing at all gives no button.
        install.folders.launcher = Some(" ".into());
        assert_eq!(
            mods_folder(&install).map(|folder| folder.kind),
            Some("mods")
        );
        install.folders.mods = None;
        install.root = None;
        assert_eq!(mods_folder(&install), None);
    }

    #[test]
    fn a_set_up_build_says_what_in_vice_mods_is_in_the_way() {
        let status = parse(SAMPLE.as_bytes()).unwrap();
        let exe = Path::new("D:/romevi/target/larpcity_larp/release/larp.exe");
        let view = |chosen, status: &Status, exists: &dyn Fn(&Path) -> bool| {
            build_view_with(
                "larpcity/larp",
                "larp",
                "larpcity_larp",
                exe,
                chosen,
                true,
                Some(status),
                exists,
            )
            .problem
        };
        let all = |_: &Path| true;
        // Everything there, the preset listed: nothing to say.
        assert_eq!(view(Some("p1"), &status, &all), None);
        assert_eq!(view(None, &status, &all), None);
        // The game folder is gone: that first, whatever else.
        let no_game = |path: &Path| !path.to_string_lossy().starts_with("D:\\GTA VI");
        assert_eq!(
            view(Some("gone"), &status, &no_game),
            Some(Problem::FolderMissing {
                folder: "D:\\GTA VI".into()
            })
        );
        // The chosen preset deleted in the app.
        assert_eq!(view(Some("gone"), &status, &all), Some(Problem::PresetGone));
        // No mod loader on the install anymore.
        let mut bare = status.clone();
        bare.installs[0].method = None;
        assert_eq!(view(Some("p1"), &bare, &all), Some(Problem::NoLoader));
        // The launcher moved the build: only a problem while the old program is gone.
        let mut moved = status.clone();
        moved.installs[0].program = Some("E:\\Old\\larp.exe".into());
        assert_eq!(view(Some("p1"), &moved, &all), None);
        let old_gone = |path: &Path| !path.to_string_lossy().starts_with("E:\\Old");
        assert_eq!(view(Some("p1"), &moved, &old_gone), Some(Problem::Moved));
        // The same program written another way is not a move.
        let mut spelled = status.clone();
        spelled.installs[0].program =
            Some("d:/romevi/target/larpcity_larp/release/LARP.exe".into());
        let none_but_game = |path: &Path| path.to_string_lossy().starts_with("D:\\GTA VI");
        assert_eq!(view(Some("p1"), &spelled, &none_but_game), None);
        // Not set up, or signed out: the step says it, not a problem.
        let out = parse(br#"{"schema": 1, "auth": "signedOut"}"#).unwrap();
        assert_eq!(view(Some("p1"), &out, &|_: &Path| false), None);
    }

    #[test]
    fn a_build_shows_its_preset_only_when_the_app_lists_it() {
        let status = parse(SAMPLE.as_bytes()).unwrap();
        let exe = Path::new("D:/romevi/target/larpcity_larp/release/larp.exe");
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
        let row = view(Some("p1"), Some(&status));
        assert_eq!(
            (row.preset.as_deref(), row.preset_name.as_deref()),
            (Some("p1"), Some("Driving"))
        );
        assert_eq!(
            (row.count, row.step, row.loader, row.runtime),
            (1, Step::Ready, true, "larp")
        );
        assert_eq!(row.install.as_deref(), Some("01M"));
        // A preset deleted in the app, or none chosen: clean Play.
        assert_eq!(view(Some("gone"), Some(&status)).preset, None);
        assert_eq!(view(None, Some(&status)).preset, None);
        // An older app (no `profile` in supports, or no status file): no presets at all.
        let old = parse(br#"{"schema": 1, "auth": "signedIn", "tester": true}"#).unwrap();
        let row = view(Some("p1"), Some(&old));
        assert!(!row.presets_known && row.preset.is_none() && row.presets.is_empty());
        assert_eq!(view(Some("p1"), None).step, Step::Unknown);
    }

    #[test]
    fn a_preset_says_which_mods_load_on_the_build() {
        let status = parse(SAMPLE.as_bytes()).unwrap();
        let install = status.linked("larpcity_larp").unwrap();
        let (presets, mods) = presets_of(install, Some("p1"), "cnf-larp");
        assert_eq!(presets[0].name, "Driving");
        assert_eq!(presets[0].count, 1);
        assert!(mods[0].works);
        let (_, mods) = presets_of(install, Some("p1"), "revictory");
        assert!(!mods[0].works);
        let (_, none) = presets_of(install, None, "cnf-larp");
        assert!(none.is_empty());
    }
}
