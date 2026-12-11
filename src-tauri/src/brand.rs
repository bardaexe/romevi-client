//! Who the launcher is and where it talks to: one place for the names, links and folders.
//!
//! State of Leonida's launcher is a fork of VILauncher by the VIPortLive team, itself a fork of
//! Mandyhub by Zettrox (GPL-3.0-or-later). The credits stay in Settings › About and LEGAL.md.

/// The launcher's name, in the title bar, the folders and the updater.
pub const NAME: &str = "State of Leonida";
/// Who makes it.
pub const TEAM: &str = msg_str!("State of Leonida team");
/// The community the launcher belongs to: the old launcher's Community link.
pub const SITE: &str = "https://fluxer.gg/MuJHg9H3";
pub const SITE_LABEL: &str = "Community";
/// Where players can support the launcher's maker. Empty: Settings › About and the support
/// notice show nothing.
pub const SUPPORT: &str = "";
pub const SUPPORT_LABEL: &str = "";
/// The upstream the launcher is forked from, credited in Settings › About.
#[allow(dead_code)] // Settings › About, in the rebrand step.
pub const UPSTREAM: &str = "VILauncher by the VIPortLive team, based on Mandyhub by Zettrox";
/// The launcher's own code. Private: players who get the launcher are offered its source on
/// request, as GPL-3.0-or-later asks (LEGAL.md).
pub const REPOSITORY: &str = "bardaexe/vilauncher";
pub const SOURCE_URL: &str = "https://github.com/bardaexe/vilauncher";
/// The release download the updater looks for, for this system. The macOS
/// bundle is a `.app.tar.gz` of a universal binary; Windows ships a portable exe.
#[cfg(windows)]
pub const RELEASE_ASSET: &str = "StateOfLeonida.exe";
#[cfg(target_os = "macos")]
pub const RELEASE_ASSET: &str = "StateOfLeonida-macos.app.tar.gz";
#[cfg(all(unix, not(target_os = "macos")))]
pub const RELEASE_ASSET: &str = "StateOfLeonida.AppImage";

/// The operator's update host: `<FEED_BASE>/Channels/<channel>/latest.json` for each build
/// channel and `<FEED_BASE>/Launcher/latest.json` for the launcher (leonida/feed.rs). Set it to
/// the public host before a release; `LEONIDA_FEED_BASE` overrides it when the launcher runs.
#[allow(dead_code)] // The channel library, in the channels step.
pub const FEED_BASE: &str = "http://127.0.0.1:46060/";
/// The Ed25519 key that signs the feeds: the public half of the operator's offline signing key,
/// as 64 hex digits or the old launcher's PEM. Never the private key.
#[allow(dead_code)] // The channel library, in the channels step.
pub const FEED_KEY: &str = "MCowBQYDK2VwAyEAIQ7ffirsotTNCBfcPLDPr9ijBh+AozWFFEI1FX5S1HM=";

/// The feeds' address and key. The address can be pointed elsewhere with `LEONIDA_FEED_BASE`
/// (a test host); the key only in a debug build (`LEONIDA_FEED_KEY`), so a release launcher
/// trusts nothing but the key built into it.
#[allow(dead_code)] // The channel library, in the channels step.
pub fn feed_config() -> Result<crate::leonida::feed::Config, String> {
    let base = std::env::var("LEONIDA_FEED_BASE").unwrap_or_else(|_| FEED_BASE.to_owned());
    let key = if cfg!(debug_assertions) {
        std::env::var("LEONIDA_FEED_KEY").unwrap_or_else(|_| FEED_KEY.to_owned())
    } else {
        FEED_KEY.to_owned()
    };
    crate::leonida::feed::Config::new(&base, &key)
}

/// The ranked list of community builds the library shows: actiVIty's (activity.wtf), read when
/// the launcher has a key for it (`activity_key`). Without a key, or while actiVIty is down, the
/// library comes from `PROJECT_SOURCES` as before.
pub const ACTIVITY_BUILDS: &str = "https://activity.wtf/api/v1/builds";
/// A build's newest repository events (`?build=<id>`), read when its page opens.
pub const ACTIVITY_FEED: &str = "https://activity.wtf/api/v1/activity";
pub const ACTIVITY_NAME: &str = "actiVIty";

/// The actiVIty API key. It is never in the source: it is read from `VILAUNCHER_ACTIVITY_KEY`
/// when the launcher runs, else when it was built (a CI secret). None while neither is set.
pub fn activity_key() -> Option<String> {
    std::env::var("VILAUNCHER_ACTIVITY_KEY")
        .ok()
        .or_else(|| option_env!("VILAUNCHER_ACTIVITY_KEY").map(str::to_owned))
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
}

/// What is known about takedowns, mirrors, branches and picture accuracy, tried in order:
/// VIPortLive's launcher feed (PortWatch's tracker with VIPortLive's corrections and hidden
/// entries applied), then PortWatch's own file if VIPortLive is down. It is laid over
/// actiVIty's list, and is the whole list while actiVIty can't be read.
pub const PROJECT_SOURCES: &[(&str, &str)] = &[
    ("VIPortLive", "https://viportlive.com/api/launcher"),
    ("PortWatch", "https://portwatch-vi.xyz/data/tracker.json"),
];

/// The Discord application whose name shows as "Playing ..." on the player's profile, when they
/// turn on Settings > General > "Show what I'm playing on Discord" (discord.rs). Paste the
/// application ID from discord.com/developers/applications here. While it is empty the
/// feature does nothing and its setting is hidden.
pub const DISCORD_APP_ID: &str = "";

/// The folder under the system's data folder: projects, pictures and
/// settings. Windows: `%LOCALAPPDATA%` / `%APPDATA%`. macOS: both are
/// `~/Library/Application Support`, the app's own folder there.
pub const FOLDER: &str = "StateOfLeonida";
/// The launcher's earlier names: settings are carried over from these and
/// already installed projects are found there (see `migrate_old_folders`). None: State of
/// Leonida's launcher starts fresh, and the old Electron launcher's game folder is read by
/// leonida/ instead.
pub const LEGACY_FOLDERS: &[&str] = &[];

/// The data folder (projects, pictures): `%LOCALAPPDATA%` on Windows, the
/// platform's own data folder elsewhere.
pub fn local_base() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("LOCALAPPDATA")
            .map(Into::into)
            .unwrap_or_else(data_base)
    }
    #[cfg(not(windows))]
    {
        data_base()
    }
}

/// The settings folder: `%APPDATA%` on Windows, the platform's own data
/// folder elsewhere.
pub fn roaming_base() -> std::path::PathBuf {
    #[cfg(windows)]
    {
        std::env::var_os("APPDATA")
            .map(Into::into)
            .unwrap_or_else(data_base)
    }
    #[cfg(not(windows))]
    {
        data_base()
    }
}

/// `~/Library/Application Support` on macOS, `$XDG_DATA_HOME` (else
/// `~/.local/share`) elsewhere.
fn data_base() -> std::path::PathBuf {
    let home = std::env::var_os("HOME").map(std::path::PathBuf::from);
    if cfg!(target_os = "macos") {
        return home
            .map(|h| h.join("Library").join("Application Support"))
            .unwrap_or_else(|| ".".into());
    }
    std::env::var_os("XDG_DATA_HOME")
        .map(Into::into)
        .or_else(|| home.map(|h| h.join(".local").join("share")))
        .unwrap_or_else(|| ".".into())
}

/// What the launcher calls itself to web servers.
pub const USER_AGENT: &str = concat!("StateOfLeonida/", env!("CARGO_PKG_VERSION"));

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_settings_and_projects_folders_are_under_one_data_folder() {
        if cfg!(windows) {
            return;
        }
        // On macOS the roaming and local folders are the same Application
        // Support folder, so settings and projects never split apart.
        assert_eq!(local_base(), roaming_base());
        if cfg!(target_os = "macos") {
            assert!(local_base().ends_with("Library/Application Support"));
        }
    }

    #[test]
    fn the_release_asset_matches_the_system() {
        if cfg!(windows) {
            assert_eq!(RELEASE_ASSET, "StateOfLeonida.exe");
        }
        if cfg!(target_os = "macos") {
            assert!(RELEASE_ASSET.ends_with(".app.tar.gz"));
        }
    }
}
