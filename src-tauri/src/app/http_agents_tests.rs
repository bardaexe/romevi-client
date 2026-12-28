// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every HTTP agent the launcher builds (`net/http.rs`), listed with its settings. It lives in
//! `app`, above every area that keeps one.

use crate::net::http::Http;

/// Every agent the launcher builds, with its settings as they were before they came here.
#[test]
fn every_agent_keeps_its_settings() {
    let agents: &[(&str, Http)] = &[
        ("bench aggregate", crate::bench::AGGREGATE_HTTP),
        ("download links", crate::net::download::LINK_HTTP),
        ("agility package", crate::fix::diagnose::PACKAGE_HTTP),
        ("github api", crate::net::github::API_HTTP),
        ("prebuilt shaders", crate::play::warm::PREBUILT_HTTP),
        ("release lookup", crate::build::release::LOOKUP_HTTP),
        ("release asset", crate::build::release::ASSET_HTTP),
        ("reshade", crate::mods::reshade::RESHADE_HTTP),
        ("account", crate::online::account::ACCOUNT_HTTP),
        ("account events", crate::online::live::EVENTS_HTTP),
        ("portal check", crate::online::portal_reach::REACH_HTTP),
        ("portal client", crate::online::client::CLIENT_HTTP),
        (
            "client runtimes",
            crate::online::client_runtimes::RUNTIME_HTTP,
        ),
        ("update feed", crate::online::feed::FEED_HTTP),
        ("server list", crate::online::servers::SERVERS_HTTP),
        (
            "blocked mods",
            crate::online::server_mods::block_list::BLOCKED_HTTP,
        ),
        (
            "server mods",
            crate::online::server_mods::addresses::PACKAGE_HTTP,
        ),
        (
            "vice mods sign-in",
            crate::online::server_mods::vice_mods::SIGN_IN_HTTP,
        ),
        ("launcher update", crate::selfupdate::UPDATE_HTTP),
        ("launcher file", crate::selfupdate::UPDATE_FILE_HTTP),
        ("vice mods", crate::mods::vice_mods::VICE_MODS_HTTP),
    ];
    let shown: Vec<String> = agents
        .iter()
        .map(|(name, http)| format!("{name}: {}", http.describe()))
        .collect();
    let launcher = concat!("ROMEVI/", env!("CARGO_PKG_VERSION"));
    assert_eq!(launcher, crate::core::brand::USER_AGENT);
    assert_eq!(
        shown,
        [
            "bench aggregate: connect - read - total 20 redirects - proxy-env false agent launcher",
            "download links: connect 20 read 60 total - redirects 10 proxy-env false agent launcher",
            "agility package: connect - read - total 180 redirects - proxy-env false agent launcher",
            "github api: connect - read - total 20 redirects 0 proxy-env false agent launcher",
            "prebuilt shaders: connect 30 read 120 total - redirects - proxy-env false agent launcher",
            "release lookup: connect - read - total 20 redirects 0 proxy-env false agent launcher",
            "release asset: connect 30 read 120 total - redirects - proxy-env false agent launcher",
            "reshade: connect 20 read 60 total - redirects - proxy-env false agent launcher",
            "account: connect 8 read - total 20 redirects - proxy-env true agent launcher",
            "account events: connect 8 read 60 total - redirects 0 proxy-env true agent launcher",
            "portal check: connect 2 read - total 3 redirects - proxy-env true agent launcher",
            "portal client: connect 15 read 60 total - redirects - proxy-env false agent launcher",
            "client runtimes: connect 15 read 60 total - redirects - proxy-env false agent launcher",
            "update feed: connect - read - total 15 redirects 0 proxy-env false agent launcher",
            "server list: connect 8 read - total 15 redirects - proxy-env true agent launcher",
            "blocked mods: connect 5 read - total 10 redirects 0 proxy-env true agent launcher",
            "server mods: connect 15 read 60 total - redirects 0 proxy-env false agent launcher",
            "vice mods sign-in: connect 10 read - total 20 redirects 0 proxy-env false agent launcher",
            "launcher update: connect - read - total 30 redirects - proxy-env false agent launcher",
            "launcher file: connect 15 read 30 total - redirects - proxy-env false agent launcher",
            "vice mods: connect 20 read 60 total - redirects - proxy-env false agent launcher",
        ]
    );
}
