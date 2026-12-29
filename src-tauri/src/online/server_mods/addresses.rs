// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Where a mod's package may be fetched from: `https` at a few hosts, redirects only among them, each
//! step checked before it is asked.

use crate::net::http::Http;
use crate::net::transfer::{get, miss_of, Miss, Source};
use url::Url;

/// A package's request. Redirects are followed here, one by one ([`Pinned`]).
pub(crate) const PACKAGE_HTTP: Http = Http::split(15, 60).redirects(0);
/// The most redirects followed.
const MAX_REDIRECTS: usize = 5;
/// The port of `https`.
const HTTPS_PORT: u16 = 443;
/// The Git sites, where GitHub keeps the files of releases, and ViperMods: whoever asks gets the file.
const OPEN_HOSTS: [&str; 6] = [
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "gitlab.com",
    "codeberg.org",
    VIPER_MODS_HOST,
];
pub(super) const VIPER_MODS_HOST: &str = "viper-mods.com";
/// Vice Mods, with every host below it.
pub(super) const VICE_MODS_HOST: &str = "vicemods6.com";

/// Whose hosts an address may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Hosts {
    /// The ones that need no account.
    Open,
    ViceMods,
}

impl Hosts {
    fn has(self, host: &str) -> bool {
        match self {
            Hosts::Open => OPEN_HOSTS.contains(&host),
            Hosts::ViceMods => is_vice_mods(host),
        }
    }
}

pub(super) fn is_vice_mods(host: &str) -> bool {
    host == VICE_MODS_HOST
        || host
            .strip_suffix(VICE_MODS_HOST)
            .is_some_and(|below| below.ends_with('.'))
}

/// `address`, when it is a plain `https` address of a host `allowed` takes.
pub(super) fn checked(address: &str, allowed: impl Fn(&str) -> bool) -> Option<Url> {
    let url = Url::parse(address).ok()?;
    let plain = url.scheme() == "https"
        && url.username().is_empty()
        && url.password().is_none()
        && url.port_or_known_default() == Some(HTTPS_PORT);
    (plain && url.host_str().is_some_and(allowed)).then_some(url)
}

/// The file at `url`, for [`crate::net::transfer`].
pub(super) struct Pinned {
    pub url: String,
    pub hosts: Hosts,
}

fn elsewhere() -> Miss {
    Miss::Never(msg_str!("its address leads to a place ROME VI does not download mods from").into())
}

fn refused(error: ureq::Error) -> String {
    match error {
        ureq::Error::Status(status, _) => msg!("the site answered {status}"),
        ureq::Error::Transport(error) => error.to_string(),
    }
}

/// Where the redirect `answer` of `from` leads.
fn next(answer: &ureq::Response, from: &Url, hosts: Hosts) -> Result<Url, Miss> {
    let to = answer.header("location").and_then(|to| from.join(to).ok());
    to.and_then(|to| checked(to.as_str(), |host| hosts.has(host)))
        .ok_or_else(elsewhere)
}

impl Source for Pinned {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        let mut url = checked(&self.url, |host| self.hosts.has(host)).ok_or_else(elsewhere)?;
        for _ in 0..=MAX_REDIRECTS {
            let answer = get(&PACKAGE_HTTP.agent(), url.as_str(), from).map_err(|error| {
                match miss_of(error, refused) {
                    // The address stays, and so does the answer.
                    Miss::Refused(why) => Miss::Never(why),
                    miss => miss,
                }
            })?;
            if !(300..400).contains(&answer.status()) {
                return Ok(answer);
            }
            url = next(&answer, &url, self.hosts)?;
        }
        Err(elsewhere())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_plain_https_addresses_of_the_known_hosts_are_opened() {
        let open = |address: &str| checked(address, |host| Hosts::Open.has(host)).is_some();
        for good in [
            "https://github.com/a/b/releases/download/v1/b.zip",
            "https://release-assets.githubusercontent.com/x?y=1",
            "https://codeberg.org:443/a/b",
            "https://viper-mods.com/mods/a.zip?v=1.0.0",
        ] {
            assert!(open(good), "{good}");
        }
        for bad in [
            "http://github.com/a",
            "https://github.com:8443/a",
            "https://user:pass@github.com/a",
            "https://github.com@example.com/a",
            "https://github.com.example.com/a",
            "https://raw.githubusercontent.com/a",
            "https://127.0.0.1/a",
            "https://viper-mods.com.example.com/a",
            "https://notviper-mods.com/a",
            "file:///c:/a",
            "https://vicemods6.com/a",
            "",
        ] {
            assert!(!open(bad), "{bad}");
        }
        let vice = |address: &str| checked(address, |host| Hosts::ViceMods.has(host)).is_some();
        assert!(vice("https://vicemods6.com/a") && vice("https://cdn.vicemods6.com/a"));
        assert!(!vice("https://notvicemods6.com/a") && !vice("https://github.com/a"));
    }

    #[test]
    fn a_redirect_stays_among_the_hosts() {
        let from = Url::parse("https://github.com/a/b").unwrap();
        let leads = |to: &str| {
            let text = format!("HTTP/1.1 302 Found\r\nLocation: {to}\r\n\r\n");
            next(&text.parse().unwrap(), &from, Hosts::Open).map(String::from)
        };
        assert_eq!(leads("/c").unwrap(), "https://github.com/c");
        assert!(leads("https://objects.githubusercontent.com/c").is_ok());
        for bad in [
            "https://example.com/c",
            "http://github.com/c",
            "//evil.org/c",
        ] {
            assert_eq!(leads(bad), Err(elsewhere()), "{bad}");
        }
        let pinned = Pinned {
            url: "https://example.com/a".into(),
            hosts: Hosts::Open,
        };
        assert!(matches!(pinned.open(0), Err(Miss::Never(_))));
    }
}
