// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Who the launcher is and where it talks to: one place for the names, links and folders.
//!
//! This launcher started as a fork of VILauncher by the VIPortLive team, itself a fork of
//! Mandyhub by Zettrox (GPL-3.0-or-later), and has been heavily changed since: the files from
//! them stay under the GPL, the files written for ROME VI are source-available (the root
//! LICENSE). The credits and licenses are in Settings › About › Licenses.

/// The launcher's name, in the title bar, the folders and the updater.
pub const NAME: &str = "ROME VI";
/// Who makes it.
pub const TEAM: &str = msg_str!("ROME VI team");
/// ROME VI's website: the Website button in Settings. The community on Fluxer is the
/// library's Fluxer button (`FLUXER_INVITE` in library-view.tsx).
pub const SITE: &str = "https://romevi.net";
pub const SITE_LABEL: &str = msg_str!("Website");
/// Where players can support the launcher's maker. Empty: Settings › About and the support
/// notice show nothing.
pub const SUPPORT: &str = "";
pub const SUPPORT_LABEL: &str = "";
/// The upstream the launcher is forked from, credited in Settings › About.
#[allow(dead_code)] // Settings › About, in the rebrand step.
pub const UPSTREAM: &str = "VILauncher by the VIPortLive team, based on Mandyhub by Zettrox";
/// The launcher's repository: the source of each release is there at its tag (`v<version>`),
/// and the portal's Licenses page links to it.
pub const SOURCE_URL: &str = "https://github.com/bardaexe/romevi-client";
/// The file name each system's launcher is published under on the portal (updater.rs). The macOS
/// bundle is a `.app.tar.gz` of a universal binary; Windows ships a portable exe.
#[cfg(windows)]
pub const RELEASE_ASSET: &str = "romevi.exe";
#[cfg(target_os = "macos")]
pub const RELEASE_ASSET: &str = "romevi-macos.app.tar.gz";
#[cfg(all(unix, not(target_os = "macos")))]
pub const RELEASE_ASSET: &str = "romevi.AppImage";

/// The operator's update host: `<FEED_BASE>/Channels/<channel>/latest.json` for each build
/// channel and `<FEED_BASE>/Launcher/latest.json` for the launcher (romevi/feed.rs). Set it to
/// the public host before a release; `ROMEVI_FEED_BASE` overrides it when the launcher runs.
#[allow(dead_code)] // The channel library, in the channels step.
pub const FEED_BASE: &str = "http://127.0.0.1:46060/";
/// The Ed25519 key that signs the feeds: the public half of the operator's offline signing key,
/// as 64 hex digits or the old launcher's PEM. Never the private key.
#[allow(dead_code)] // The channel library, in the channels step.
pub const FEED_KEY: &str = "MCowBQYDK2VwAyEAIQ7ffirsotTNCBfcPLDPr9ijBh+AozWFFEI1FX5S1HM=";

/// The feeds' address and key (for romevi/feed.rs `Config::new`). The address can be pointed
/// elsewhere with `ROMEVI_FEED_BASE` (a test host); the key only in a debug build
/// (`ROMEVI_FEED_KEY`), so a release launcher trusts nothing but the key built into it.
#[allow(dead_code)] // The channel library, in the channels step.
pub fn feed_source() -> (String, String) {
    let base = std::env::var("ROMEVI_FEED_BASE").unwrap_or_else(|_| FEED_BASE.to_owned());
    let key = if cfg!(debug_assertions) {
        std::env::var("ROMEVI_FEED_KEY").unwrap_or_else(|_| FEED_KEY.to_owned())
    } else {
        FEED_KEY.to_owned()
    };
    (base, key)
}

/// The Ed25519 keys a release's manifest may be signed with (net/release_manifest.rs): the public
/// halves only, each the `x` of `https://api.romevi.net/api/v1/downloads/keys`. romevi-server's
/// `crates/romevi-mod` carries the same ones; both are tested against one list
/// (`tests/next-version.json`). A new key joins the list, and that launcher is published, before the
/// portal signs with it.
pub const RELEASE_KEYS: &[&str] = &["JN8AqBaXHiR_CPeZnBYaC2bX3rnZYTe5GblD6pqcIfk"];

/// The Ed25519 keys the anti-cheat's manifest may be signed with (online/guard.rs), public halves
/// only, as in [`RELEASE_KEYS`]. The anti-cheat is a separate program with keys of its own. While
/// this is empty the launcher has none, and says so.
pub const GUARD_KEYS: &[&str] = &[];

/// The ROME VI portal: accounts, the server list, licenses. `ROMEVI_PORTAL_URL` overrides it
/// when the launcher runs (a local portal while developing).
pub const PORTAL_URL: &str = "https://portal.romevi.net";

pub fn portal_url() -> String {
    std::env::var("ROMEVI_PORTAL_URL")
        .ok()
        .filter(|url| url.starts_with("https://") || url.starts_with("http://"))
        .unwrap_or_else(|| PORTAL_URL.to_owned())
        .trim_end_matches('/')
        .to_owned()
}

/// A build's newest repository events (`?build=<id>`), read when its page opens.
pub const ACTIVITY_FEED: &str = "https://activity.wtf/api/v1/activity";
pub const ACTIVITY_NAME: &str = "actiVIty";

/// The actiVIty API key. It is never in the source: it is read from `ROMEVI_ACTIVITY_KEY`
/// when the launcher runs, else when it was built (a CI secret). None while neither is set.
pub fn activity_key() -> Option<String> {
    std::env::var("ROMEVI_ACTIVITY_KEY")
        .ok()
        .or_else(|| option_env!("ROMEVI_ACTIVITY_KEY").map(str::to_owned))
        .map(|key| key.trim().to_owned())
        .filter(|key| !key.is_empty())
}

/// ROME VI's Discord application: its name shows as "Playing ROME VI" on the player's profile
/// while Settings > General > "Show what I'm playing on Discord" is on (discord.rs, on by
/// default). The Application ID of "ROME VI" at discord.com/developers/applications: public, no
/// secret. Without a valid one only servers that set an application of their own show on Discord.
pub const DISCORD_APP_ID: &str = "1584889442659729500";
/// The large picture of ROME VI's Discord presence: the name of an asset uploaded to that
/// application (Rich Presence › Art Assets), 512 x 512 or larger. The rest of the presence does
/// not wait for it.
pub const DISCORD_LOGO: &str = "logo";

/// The folder under the system's data folder: projects, pictures and
/// settings. Windows: `%LOCALAPPDATA%` / `%APPDATA%`. macOS: both are
/// `~/Library/Application Support`, the app's own folder there.
pub const FOLDER: &str = "romevi";
/// The launcher's earlier names: settings are carried over from these and
/// already installed projects are found there (see `migrate_old_folders`). ROME VI was
/// LeonidaMP before; the old Electron launcher's game folder is read by romevi/ instead.
pub const LEGACY_FOLDERS: &[&str] = &["LeonidaMP"];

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
pub const USER_AGENT: &str = concat!("ROMEVI/", env!("CARGO_PKG_VERSION"));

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
            assert_eq!(RELEASE_ASSET, "romevi.exe");
        }
        if cfg!(target_os = "macos") {
            assert!(RELEASE_ASSET.ends_with(".app.tar.gz"));
        }
    }
}
