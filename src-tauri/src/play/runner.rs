// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Windows builds on a Mac or on Linux. The builds in the list are Windows programs that draw
//! with Direct3D 12; on macOS a compatibility runner starts them, and its D3DMetal turns that
//! into Metal. The runner is CrossOver (a bottle) or a Wine build such as Apple's Game
//! Porting Toolkit (a prefix folder). On Linux it is Proton (Steam's, or GE-Proton), whose
//! vkd3d-proton turns Direct3D 12 into Vulkan, or plain Wine; the newest GE-Proton is used
//! unless the player chose another in Settings (proton.rs finds them). Only a Windows program
//! goes through a runner: native programs, and Windows itself, are untouched.
//!
//! MetalFX: CrossOver's per-bottle DLSS setting runs a game's DLSS on Apple's MetalFX
//! (D3DMetal and DXMT only, and only while DLSS is on in the game). The launcher cannot set
//! that switch; it lets the game's own DLSS path run without an NVIDIA card, from a
//! Streamline folder the player chose (NVIDIA's files are only checked on Windows).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Mutex;

/// Which runner the player chose.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Kind {
    #[default]
    None,
    #[serde(rename = "crossover")]
    CrossOver,
    Wine,
    /// Linux: a Proton install.
    Proton,
}

/// The player's runner settings, as saved.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(crate) struct Choice {
    pub(crate) kind: Kind,
    /// CrossOver: the bottle's name.
    pub(crate) bottle: String,
    /// Wine: its program (wine64 or wine).
    pub(crate) wine: String,
    /// Wine: the prefix folder (WINEPREFIX).
    pub(crate) prefix: String,
    /// Let the game's DLSS run through the runner's MetalFX.
    pub(crate) metalfx: bool,
    /// NVIDIA's Streamline files for that DLSS path, from the player's own download.
    pub(crate) streamline_dir: String,
    /// Linux: the Proton folder chosen; empty for the newest found.
    pub(crate) proton: String,
}

/// A runner that is there and can start a program.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Runner {
    CrossOver {
        wine: PathBuf,
        bottle: String,
    },
    Wine {
        wine: PathBuf,
        prefix: PathBuf,
    },
    /// `proton`: the install's folder; `compat`: the launcher's own `STEAM_COMPAT_DATA_PATH`
    /// (Proton makes its prefix in `compat/pfx`); `steam`: Steam's folder, else `compat`.
    Proton {
        proton: PathBuf,
        compat: PathBuf,
        steam: PathBuf,
    },
}

/// Where CrossOver's command-line `wine` is, inside the app.
const CROSSOVER_WINE: &str = "Contents/SharedSupport/CrossOver/bin/wine";

fn home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

/// CrossOver's `wine`, from /Applications or ~/Applications.
pub(crate) fn crossover_wine() -> Option<PathBuf> {
    let mut apps = vec![PathBuf::from("/Applications")];
    apps.extend(home().map(|home_dir| home_dir.join("Applications")));
    apps.into_iter()
        .map(|dir| dir.join("CrossOver.app").join(CROSSOVER_WINE))
        .find(|wine| wine.is_file())
}

/// Where CrossOver keeps its bottles.
fn bottles_dir() -> Option<PathBuf> {
    home().map(|home_dir| home_dir.join("Library/Application Support/CrossOver/Bottles"))
}

/// The names of the CrossOver bottles on this Mac, sorted.
pub(crate) fn bottles() -> Vec<String> {
    let Some(dir) = bottles_dir() else {
        return Vec::new();
    };
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.path().join("cxbottle.conf").is_file())
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    names
}

/// A Wine program in the usual places: the Game Porting Toolkit's Homebrew install first.
pub(crate) fn found_wine() -> Option<PathBuf> {
    [
        "/usr/local/opt/game-porting-toolkit/bin/wine64",
        "/opt/homebrew/opt/game-porting-toolkit/bin/wine64",
        "/usr/local/bin/wine64",
        "/opt/homebrew/bin/wine64",
        "/usr/local/bin/wine",
        "/opt/homebrew/bin/wine",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|wine| wine.is_file())
}

/// The runner the choice names, or why it cannot start anything. None: no runner chosen.
pub(crate) fn resolve(choice: &Choice) -> Result<Option<Runner>, String> {
    if cfg!(target_os = "linux") {
        return resolve_linux(choice, &Places::here());
    }
    resolve_mac(choice)
}

/// Why a Windows build cannot start on Linux when no runner is there.
pub(crate) const NO_PROTON: &str = msg_str!("Windows builds need Proton on Linux, and none was found. Install Steam with Proton (or GE-Proton), then choose it in Settings under Windows builds.");

/// What the Linux runner is looked for in: the home folder, the `PATH`, and the launcher's
/// own compatibility folder (`STEAM_COMPAT_DATA_PATH`, and plain Wine's default prefix).
pub(crate) struct Places {
    pub(crate) home: Option<PathBuf>,
    pub(crate) path: Option<std::ffi::OsString>,
    pub(crate) compat: PathBuf,
    /// The Proton installs, best first (proton.rs).
    pub(crate) protons: Vec<crate::play::proton::Install>,
}

/// The Proton installs found in the last few seconds: the window asks often.
static FOUND: Mutex<Option<(std::time::Instant, Vec<crate::play::proton::Install>)>> =
    Mutex::new(None);

impl Places {
    pub(crate) fn here() -> Self {
        /// How long a search for Proton installs is reused, in seconds.
        const PROTONS_FRESH_SECS: u64 = 5;
        let home = home();
        let protons = {
            let mut found = FOUND.lock().unwrap();
            match found.as_ref() {
                Some((at, protons))
                    if at.elapsed() < std::time::Duration::from_secs(PROTONS_FRESH_SECS) =>
                {
                    protons.clone()
                }
                _ => {
                    let protons = home
                        .as_deref()
                        .map(crate::play::proton::find)
                        .unwrap_or_default();
                    *found = Some((std::time::Instant::now(), protons.clone()));
                    protons
                }
            }
        };
        Places {
            home,
            path: crate::platform::with_tool_dirs(std::env::var_os("PATH")),
            compat: crate::core::dirs::workspace().join("proton"),
            protons,
        }
    }

    /// Wine on the `PATH`.
    pub(crate) fn wine(&self) -> Option<PathBuf> {
        ["wine", "wine64"]
            .into_iter()
            .find_map(|name| crate::play::proton::on_path(name, self.path.as_deref()))
    }

    fn proton(&self, proton: PathBuf) -> Runner {
        let steam = self
            .home
            .as_deref()
            .and_then(crate::play::proton::steam_root)
            .unwrap_or_else(|| self.compat.clone());
        Runner::Proton {
            proton,
            compat: self.compat.clone(),
            steam,
        }
    }

    fn plain_wine(&self, wine: PathBuf, prefix: &str) -> Runner {
        let prefix = prefix.trim();
        Runner::Wine {
            wine,
            prefix: if prefix.is_empty() {
                self.compat.join("wine-prefix")
            } else {
                PathBuf::from(prefix)
            },
        }
    }
}

/// The Linux runner: the Proton chosen, else the newest found (GE-Proton first), else Wine on
/// the `PATH`; or why there is none.
pub(crate) fn resolve_linux(choice: &Choice, places: &Places) -> Result<Option<Runner>, String> {
    let chosen = choice.proton.trim();
    match choice.kind {
        Kind::Wine => {
            let wine = match choice.wine.trim() {
                "" => places.wine().ok_or_else(|| NO_PROTON.to_string())?,
                wine => PathBuf::from(wine),
            };
            if !wine.is_file() {
                let wine = wine.display();
                return Err(msg!("The Wine program {wine} is not there."));
            }
            Ok(Some(places.plain_wine(wine, &choice.prefix)))
        }
        Kind::Proton if !chosen.is_empty() => {
            let proton = PathBuf::from(chosen);
            if !proton.join("proton").is_file() {
                return Err(msg!(
                    "The Proton folder {chosen} is not there anymore. Choose another one in Settings."
                ));
            }
            Ok(Some(places.proton(proton)))
        }
        _ => {
            if let Some(newest) = places.protons.first() {
                return Ok(Some(places.proton(newest.path.clone())));
            }
            match places.wine() {
                Some(wine) => Ok(Some(places.plain_wine(wine, &choice.prefix))),
                None => Err(NO_PROTON.to_string()),
            }
        }
    }
}

/// The Mac runner the choice names.
fn resolve_mac(choice: &Choice) -> Result<Option<Runner>, String> {
    match choice.kind {
        Kind::None | Kind::Proton => Ok(None),
        Kind::CrossOver => {
            let wine = crossover_wine()
                .ok_or_else(|| msg_str!("CrossOver was not found in Applications.").to_string())?;
            let bottle = choice.bottle.trim();
            if bottle.is_empty() {
                return Err(msg_str!("Choose a CrossOver bottle in Settings.").into());
            }
            if !bottles_dir().is_some_and(|dir| dir.join(bottle).is_dir()) {
                return Err(msg!("The CrossOver bottle {bottle} was not found."));
            }
            Ok(Some(Runner::CrossOver {
                wine,
                bottle: bottle.to_string(),
            }))
        }
        Kind::Wine => {
            let wine = choice.wine.trim();
            if wine.is_empty() {
                return Err(msg_str!("Choose the Wine program in Settings.").into());
            }
            if !Path::new(wine).is_file() {
                return Err(msg!("The Wine program {wine} is not there."));
            }
            let prefix = choice.prefix.trim();
            if prefix.is_empty() {
                return Err(msg_str!("Choose a Wine prefix folder in Settings.").into());
            }
            Ok(Some(Runner::Wine {
                wine: PathBuf::from(wine),
                prefix: PathBuf::from(prefix),
            }))
        }
    }
}

/// A Mac path as the Windows program sees it: Wine shows the Mac's whole disk as drive Z:.
pub(crate) fn windows_path(path: &str) -> String {
    format!("Z:{}", path.replace('/', "\\"))
}

/// An argument with its Mac path, if it is one (`/a/b` or `--flag=/a/b`), as a Windows path.
fn translate_arg(arg: &str) -> String {
    if arg.starts_with('/') {
        return windows_path(arg);
    }
    match arg.split_once('=') {
        Some((name, value)) if name.starts_with('-') && value.starts_with('/') => {
            format!("{name}={}", windows_path(value))
        }
        _ => arg.to_string(),
    }
}

impl Runner {
    /// A command that starts `program` (a Windows program) through this runner.
    fn start(&self, program: &Path) -> Command {
        match self {
            Runner::CrossOver { wine, bottle } => {
                let mut command = Command::new(wine);
                command.args(["--bottle", bottle.as_str(), "--cx-app"]);
                command.arg(program);
                command
            }
            Runner::Wine { wine, prefix } => {
                let mut command = Command::new(wine);
                command.env("WINEPREFIX", prefix);
                command.arg(program);
                command
            }
            // As victory-linux's README starts it: `proton run <exe> <args>`.
            Runner::Proton {
                proton,
                compat,
                steam,
            } => {
                let mut command = Command::new(proton.join("proton"));
                command.arg("run").arg(program);
                command
                    .env("STEAM_COMPAT_DATA_PATH", compat)
                    .env("STEAM_COMPAT_CLIENT_INSTALL_PATH", steam);
                command
            }
        }
    }

    /// Makes the folders the runner needs (Proton's compatibility folder, Wine's prefix's
    /// parent), so its first start does not fail on them.
    fn prepare(&self) {
        let dir = match self {
            Runner::Proton { compat, .. } => Some(compat.as_path()),
            Runner::Wine { prefix, .. } => prefix.parent(),
            Runner::CrossOver { .. } => None,
        };
        if let Some(dir) = dir {
            let _ = std::fs::create_dir_all(dir);
        }
    }

    /// The Wine prefix the Windows program runs in (its `drive_c` is there).
    pub(crate) fn prefix(&self) -> Option<PathBuf> {
        match self {
            Runner::CrossOver { bottle, .. } => Some(bottles_dir()?.join(bottle)),
            Runner::Wine { prefix, .. } => Some(prefix.clone()),
            Runner::Proton { compat, .. } => Some(compat.join("pfx")),
        }
    }

    /// A Linux runner (Proton, or Wine on Linux), which draws through vkd3d-proton and needs
    /// the project's Wine settings (env_preset.rs).
    pub(crate) fn is_linux(&self) -> bool {
        matches!(self, Runner::Proton { .. })
            || (cfg!(target_os = "linux") && matches!(self, Runner::Wine { .. }))
    }

    /// For the session record.
    pub(crate) fn kind_word(&self) -> &'static str {
        match self {
            Runner::CrossOver { .. } => "crossover",
            Runner::Wine { .. } => "wine",
            Runner::Proton { .. } => "proton",
        }
    }

    /// `command` started through this runner: its program, its arguments and the `VICTORY_*`
    /// folders it is given, as the Windows program sees them, and its working folder.
    pub(crate) fn wrap(&self, command: &Command) -> Command {
        let mut out = self.start(Path::new(command.get_program()));
        for arg in command.get_args() {
            out.arg(translate_arg(&arg.to_string_lossy()));
        }
        for (name, value) in command.get_envs() {
            match value {
                Some(value) => {
                    let text = value.to_string_lossy();
                    if crate::play::script_preset::has_switch_prefix(&name.to_string_lossy())
                        && text.starts_with('/')
                    {
                        out.env(name, windows_path(&text));
                    } else {
                        out.env(name, value);
                    }
                }
                None => {
                    out.env_remove(name);
                }
            }
        }
        if let Some(dir) = command.get_current_dir() {
            out.current_dir(dir);
        }
        out
    }

    /// The Windows user's AppData\Local in the bottle or prefix, where the game keeps its
    /// F1 menu file. The user folder that already has the game's folder wins.
    pub(crate) fn local_app_data(&self) -> Option<PathBuf> {
        let root = self.prefix()?;
        let users = root.join("drive_c").join("users");
        let local = |user: &str| users.join(user).join("AppData").join("Local");
        let names: Vec<String> = std::fs::read_dir(&users)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|entry| entry.file_name().into_string().ok())
            .filter(|name| name != "Public")
            .collect();
        if let Some(name) = names
            .iter()
            .find(|name| local(name).join("ProjectNeptune").is_dir())
        {
            return Some(local(name));
        }
        let preferred = match self {
            Runner::CrossOver { .. } => "crossover".to_string(),
            Runner::Wine { .. } => std::env::var("USER").unwrap_or_default(),
            Runner::Proton { .. } => "steamuser".to_string(),
        };
        names
            .iter()
            .find(|name| **name == preferred)
            .or(names.first())
            .map(|name| local(name))
    }

    /// Ends every Windows program in the bottle or prefix (Wine's own `wineboot --kill`;
    /// Proton's `wineserver -k`).
    pub(crate) fn end_all(&self) {
        let Some(mut command) = self.end_all_command() else {
            return;
        };
        let _ = command
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    }

    fn end_all_command(&self) -> Option<Command> {
        if let Runner::Proton { proton, compat, .. } = self {
            // `files` in today's Protons, `dist` in older ones.
            let server = ["files", "dist"]
                .iter()
                .map(|dir| proton.join(dir).join("bin").join("wineserver"))
                .find(|server| server.is_file())?;
            let mut command = Command::new(server);
            command.arg("-k").env("WINEPREFIX", compat.join("pfx"));
            return Some(command);
        }
        let mut command = self.start(Path::new("wineboot.exe"));
        command.arg("--kill");
        Some(command)
    }

    /// For the log.
    pub(crate) fn describe(&self) -> String {
        match self {
            Runner::CrossOver { bottle, .. } => format!("CrossOver, bottle {bottle}"),
            Runner::Wine { wine, prefix } => {
                format!("Wine {}, prefix {}", wine.display(), prefix.display())
            }
            Runner::Proton { proton, compat, .. } => {
                format!("Proton {}, prefix {}", proton.display(), compat.display())
            }
        }
    }
}

/// The runner and MetalFX folder in use, kept from the settings (see [`apply`]).
struct Current {
    runner: Option<Runner>,
    metalfx: Option<PathBuf>,
}

static CURRENT: Mutex<Current> = Mutex::new(Current {
    runner: None,
    metalfx: None,
});

/// Takes the player's choice as the one in use; returns why the runner cannot start anything.
pub(crate) fn apply(choice: &Choice) -> Option<String> {
    let (runner, problem) = match resolve(choice) {
        Ok(runner) => (runner, None),
        Err(problem) => (None, Some(problem)),
    };
    let metalfx = (cfg!(target_os = "macos")
        && runner.is_some()
        && choice.metalfx
        && !choice.streamline_dir.trim().is_empty())
    .then(|| PathBuf::from(choice.streamline_dir.trim()));
    let mut current = CURRENT.lock().unwrap();
    current.runner = runner;
    current.metalfx = metalfx;
    problem
}

/// The runner in use, on macOS and Linux.
pub(crate) fn current() -> Option<Runner> {
    if !cfg!(any(target_os = "macos", target_os = "linux")) {
        return None;
    }
    CURRENT.lock().unwrap().runner.clone()
}

/// The Streamline folder for DLSS through MetalFX, while a runner is in use and MetalFX is on.
pub(crate) fn metalfx_dir() -> Option<PathBuf> {
    current()?;
    CURRENT.lock().unwrap().metalfx.clone()
}

/// The runner that starts `program`: on macOS or Linux, for a Windows program, with a runner
/// there.
pub(crate) fn for_program(program: &Path) -> Option<Runner> {
    let runner = current()?;
    (crate::platform::binary_kind(program) == crate::platform::Binary::Windows).then_some(runner)
}

/// Rewrites `command` to start through the runner when its program needs one; the runner when it did.
pub(crate) fn adapt(command: &mut Command) -> Option<Runner> {
    let runner = for_program(Path::new(command.get_program()))?;
    runner.prepare();
    *command = runner.wrap(command);
    Some(runner)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wine() -> Runner {
        Runner::Wine {
            wine: PathBuf::from("/opt/gptk/bin/wine64"),
            prefix: PathBuf::from("/Users/me/gptk"),
        }
    }

    #[test]
    fn mac_paths_become_drive_z() {
        assert_eq!(
            windows_path("/Users/me/Game/game.exe"),
            "Z:\\Users\\me\\Game\\game.exe"
        );
        assert_eq!(
            windows_path("/home/me/Game/game_scarlett_master.exe"),
            "Z:\\home\\me\\Game\\game_scarlett_master.exe"
        );
        assert_eq!(translate_arg("/Users/me/a"), "Z:\\Users\\me\\a");
        assert_eq!(
            translate_arg("--cache=/Users/me/c"),
            "--cache=Z:\\Users\\me\\c"
        );
        assert_eq!(translate_arg("--console"), "--console");
        assert_eq!(translate_arg("series-s"), "series-s");
        assert_eq!(translate_arg("VICTORY_X=/a"), "VICTORY_X=/a");
    }

    #[test]
    fn a_crossover_run_names_its_bottle_and_the_program() {
        let runner = Runner::CrossOver {
            wine: PathBuf::from("/Applications/CrossOver.app/w"),
            bottle: "Games".into(),
        };
        let mut command = Command::new("/Users/me/build/victory.exe");
        command.args(["run", "/Users/me/Game/game.exe", "--execute"]);
        command
            .env("VICTORY_DATA_DIR", "/Users/me/data")
            .env("VICTORY_DLSS", "1")
            .env("PATH", "/usr/bin");
        command.current_dir("/Users/me/build");
        let out = runner.wrap(&command);
        assert_eq!(out.get_program(), "/Applications/CrossOver.app/w");
        let args: Vec<_> = out
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "--bottle",
                "Games",
                "--cx-app",
                "/Users/me/build/victory.exe",
                "run",
                "Z:\\Users\\me\\Game\\game.exe",
                "--execute"
            ]
        );
        let env = |name: &str| {
            out.get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value)
                .map(|value| value.to_string_lossy().into_owned())
        };
        assert_eq!(
            env("VICTORY_DATA_DIR").as_deref(),
            Some("Z:\\Users\\me\\data")
        );
        assert_eq!(env("VICTORY_DLSS").as_deref(), Some("1"));
        // Only the game's own folders are rewritten.
        assert_eq!(env("PATH").as_deref(), Some("/usr/bin"));
        assert_eq!(out.get_current_dir(), Some(Path::new("/Users/me/build")));
    }

    #[test]
    fn a_wine_run_sets_its_prefix() {
        let out = wine().wrap(&Command::new("/b/victory.exe"));
        assert_eq!(out.get_program(), "/opt/gptk/bin/wine64");
        let args: Vec<_> = out.get_args().collect();
        assert_eq!(args, ["/b/victory.exe"]);
        assert!(out
            .get_envs()
            .any(|(key, value)| key == "WINEPREFIX" && value == Some("/Users/me/gptk".as_ref())));
    }

    #[test]
    fn a_removed_switch_stays_removed() {
        let mut command = Command::new("/b/victory.exe");
        command.env_remove("VICTORY_DLSS");
        let out = wine().wrap(&command);
        assert!(out
            .get_envs()
            .any(|(key, value)| key == "VICTORY_DLSS" && value.is_none()));
    }

    #[test]
    fn a_choice_says_what_is_missing() {
        assert_eq!(resolve_mac(&Choice::default()), Ok(None));
        let no_program = Choice {
            kind: Kind::Wine,
            ..Default::default()
        };
        assert_eq!(
            resolve_mac(&no_program),
            Err("Choose the Wine program in Settings.".to_string())
        );
        let gone = Choice {
            kind: Kind::Wine,
            wine: "/no/such/wine64".into(),
            prefix: "/p".into(),
            ..Default::default()
        };
        assert_eq!(
            resolve_mac(&gone),
            Err("The Wine program /no/such/wine64 is not there.".to_string())
        );
        let me = std::env::current_exe().unwrap().display().to_string();
        let no_prefix = Choice {
            kind: Kind::Wine,
            wine: me.clone(),
            ..Default::default()
        };
        assert_eq!(
            resolve_mac(&no_prefix),
            Err("Choose a Wine prefix folder in Settings.".to_string())
        );
        let ready = Choice {
            kind: Kind::Wine,
            wine: me.clone(),
            prefix: "/p".into(),
            ..Default::default()
        };
        assert_eq!(
            resolve_mac(&ready),
            Ok(Some(Runner::Wine {
                wine: PathBuf::from(me),
                prefix: PathBuf::from("/p")
            }))
        );
    }

    #[test]
    fn the_game_folder_in_a_prefix_is_found() {
        let root = std::env::temp_dir().join(format!("vl-runner-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let users = root.join("drive_c").join("users");
        std::fs::create_dir_all(users.join("Public")).unwrap();
        std::fs::create_dir_all(users.join("someone").join("AppData").join("Local")).unwrap();
        std::fs::create_dir_all(
            users
                .join("player")
                .join("AppData")
                .join("Local")
                .join("ProjectNeptune"),
        )
        .unwrap();
        let runner = Runner::Wine {
            wine: PathBuf::from("/w"),
            prefix: root.clone(),
        };
        assert_eq!(
            runner.local_app_data(),
            Some(users.join("player").join("AppData").join("Local"))
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    fn proton() -> Runner {
        Runner::Proton {
            proton: PathBuf::from("/home/me/.steam/root/compatibilitytools.d/GE-Proton11-14"),
            compat: PathBuf::from("/home/me/.local/share/romevi/proton"),
            steam: PathBuf::from("/home/me/.steam/steam"),
        }
    }

    #[test]
    fn a_proton_run_is_proton_run_with_its_folders() {
        let mut command =
            Command::new("/home/me/vil/target/x86_64-pc-windows-gnu/release/victory.exe");
        command.args([
            "run",
            "/home/me/Game/game_scarlett_master.exe",
            "--execute",
            "--console",
            "series-s",
        ]);
        command
            .env("VICTORY_CACHE_DIR", "/home/me/vil/cache")
            .env("WINEDEBUG", "-all");
        let out = proton().wrap(&command);
        assert_eq!(
            Path::new(out.get_program()),
            Path::new("/home/me/.steam/root/compatibilitytools.d/GE-Proton11-14/proton")
        );
        let args: Vec<_> = out
            .get_args()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        assert_eq!(
            args,
            [
                "run",
                "/home/me/vil/target/x86_64-pc-windows-gnu/release/victory.exe",
                "run",
                "Z:\\home\\me\\Game\\game_scarlett_master.exe",
                "--execute",
                "--console",
                "series-s"
            ]
        );
        let env = |name: &str| {
            out.get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value)
                .map(|value| value.to_string_lossy().into_owned())
        };
        assert_eq!(
            env("STEAM_COMPAT_DATA_PATH").as_deref(),
            Some("/home/me/.local/share/romevi/proton")
        );
        assert_eq!(
            env("STEAM_COMPAT_CLIENT_INSTALL_PATH").as_deref(),
            Some("/home/me/.steam/steam")
        );
        assert_eq!(
            env("VICTORY_CACHE_DIR").as_deref(),
            Some("Z:\\home\\me\\vil\\cache")
        );
        assert_eq!(env("WINEDEBUG").as_deref(), Some("-all"));
        assert_eq!(
            proton().prefix(),
            Some(PathBuf::from("/home/me/.local/share/romevi/proton/pfx"))
        );
        assert_eq!(proton().kind_word(), "proton");
        assert!(proton().is_linux());
    }

    #[test]
    fn protons_wineserver_ends_its_programs() {
        let root = std::env::temp_dir().join(format!("vl-runner-kill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let runner = Runner::Proton {
            proton: root.join("GE"),
            compat: root.join("compat"),
            steam: root.join("compat"),
        };
        // No wineserver in the install: nothing to run.
        assert!(runner.end_all_command().is_none());
        std::fs::create_dir_all(root.join("GE/files/bin")).unwrap();
        std::fs::write(root.join("GE/files/bin/wineserver"), b"").unwrap();
        let command = runner.end_all_command().unwrap();
        assert_eq!(
            Path::new(command.get_program()),
            root.join("GE/files/bin/wineserver")
        );
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["-k"]);
        assert!(command.get_envs().any(|(key, value)| key == "WINEPREFIX"
            && value.map(Path::new) == Some(root.join("compat/pfx").as_path())));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn linux_takes_the_chosen_proton_else_the_newest_else_wine() {
        let root = std::env::temp_dir().join(format!("vl-runner-linux-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let home = root.join("home");
        let tools = home.join(".steam/root/compatibilitytools.d");
        for name in ["GE-Proton10-25", "GE-Proton11-14"] {
            std::fs::create_dir_all(tools.join(name)).unwrap();
            std::fs::write(tools.join(name).join("proton"), b"").unwrap();
        }
        std::fs::create_dir_all(home.join(".steam/steam/steamapps")).unwrap();
        let bin = root.join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let places = |with_protons: bool, with_wine: bool| Places {
            home: Some(home.clone()),
            path: with_wine.then(|| bin.clone().into_os_string()),
            compat: root.join("compat"),
            protons: if with_protons {
                crate::play::proton::find(&home)
            } else {
                Vec::new()
            },
        };
        // Nothing chosen: the newest GE-Proton, with Steam's folder.
        assert_eq!(
            resolve_linux(&Choice::default(), &places(true, false)),
            Ok(Some(Runner::Proton {
                proton: tools.join("GE-Proton11-14"),
                compat: root.join("compat"),
                steam: home.join(".steam/steam"),
            }))
        );
        // The player's choice.
        let older = Choice {
            kind: Kind::Proton,
            proton: tools.join("GE-Proton10-25").display().to_string(),
            ..Default::default()
        };
        assert!(matches!(
            resolve_linux(&older, &places(true, false)),
            Ok(Some(Runner::Proton { proton, .. })) if proton == tools.join("GE-Proton10-25")
        ));
        // A chosen Proton that was removed says so.
        let gone = Choice {
            kind: Kind::Proton,
            proton: "/no/such/GE-Proton9-1".into(),
            ..Default::default()
        };
        assert_eq!(
            resolve_linux(&gone, &places(true, false)),
            Err("The Proton folder /no/such/GE-Proton9-1 is not there anymore. Choose another one in Settings.".to_string())
        );
        // No Proton: Wine on the PATH, in the launcher's own prefix.
        std::fs::write(bin.join("wine"), b"").unwrap();
        assert_eq!(
            resolve_linux(&Choice::default(), &places(false, true)),
            Ok(Some(Runner::Wine {
                wine: bin.join("wine"),
                prefix: root.join("compat").join("wine-prefix"),
            }))
        );
        // Nothing at all: what to install.
        assert_eq!(
            resolve_linux(&Choice::default(), &places(false, false)),
            Err(NO_PROTON.to_string())
        );
        std::fs::remove_dir_all(&root).unwrap();
    }
}
