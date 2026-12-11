//! The library: ROME VI's build channels, one entry each, as `romevi://<channel>`. Nothing
//! else is listed. Dev is listed only in Developer mode, which needs the developer role.

use super::feed::{self, Channel, Product};
use std::sync::atomic::{AtomicBool, Ordering};

/// A channel's id in the library, where other launchers had a repo.
pub(crate) const SCHEME: &str = "romevi://";

/// Whether the signed-in account has the developer role. Developer mode (and with it the Dev
/// channel, Mods, Network and the build tools) can only be turned on while it does. Set from the
/// account ([`super::account`]) when it is read, signed in, refreshed or signed out. Tests start
/// with it, so the developer features stay under test.
static DEVELOPER_ROLE: AtomicBool = AtomicBool::new(cfg!(test));

pub(crate) fn developer_role() -> bool {
    // Reading the saved account sets the role the first time.
    if !cfg!(test) {
        let _ = super::account::current();
    }
    DEVELOPER_ROLE.load(Ordering::Relaxed)
}

pub(crate) fn set_developer_role(on: bool) {
    if !cfg!(test) {
        DEVELOPER_ROLE.store(on, Ordering::Relaxed);
    }
}

/// The message when Developer mode is asked for without the role.
pub(crate) const NEEDS_ROLE: &str =
    msg_str!("Developer mode needs a ROME VI account with the developer role.");

pub(crate) fn repo(channel: Channel) -> String {
    format!("{SCHEME}{}", channel.id())
}

/// The channel a library entry is, if it is one.
pub(crate) fn of(repo: &str) -> Option<Channel> {
    repo.strip_prefix(SCHEME).and_then(Channel::parse)
}

/// The channels the library lists, safest first.
pub(crate) fn listed(developer: bool) -> Vec<Channel> {
    Channel::ALL
        .into_iter()
        .filter(|c| developer || !c.members_only())
        .collect()
}

/// The channel's name in the list.
pub(crate) fn name(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => "Release",
        Channel::Beta => "Beta",
        Channel::Alpha => "Alpha",
        Channel::Dev => "Dev",
    }
}

/// What the channel is for.
pub(crate) fn purpose(channel: Channel) -> &'static str {
    match channel {
        Channel::Release => msg_str!("The tested build, for everyone."),
        Channel::Beta => msg_str!("The next release, early."),
        Channel::Alpha => msg_str!("New work for testers. Expect problems."),
        Channel::Dev => msg_str!("The team's working build."),
    }
}

/// One line on what the channel's feed offers now: its version, that nothing is published yet,
/// or why the feed could not be read.
pub(crate) fn status(channel: Channel, now: u64) -> String {
    let config = match crate::brand::feed_config() {
        Ok(config) => config,
        Err(e) => return e,
    };
    match feed::fetch(&config, Product::Build(channel), None, now) {
        Ok(Some(release)) => {
            let version = release.version;
            msg!("Version {version}")
        }
        Ok(None) => msg_str!("Not published yet").to_owned(),
        Err(e) => e,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dev_is_listed_only_for_developers() {
        assert_eq!(
            listed(false),
            [Channel::Release, Channel::Beta, Channel::Alpha]
        );
        assert_eq!(listed(true), Channel::ALL);
    }

    #[test]
    fn a_channel_reads_back_from_its_entry() {
        for channel in Channel::ALL {
            assert_eq!(of(&repo(channel)), Some(channel));
        }
        assert_eq!(repo(Channel::Beta), "romevi://beta");
        assert_eq!(of("romevi://nightly"), None);
        assert_eq!(of("owner/release"), None);
    }
}
