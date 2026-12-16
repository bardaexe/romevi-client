// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's HTTP proxy (Settings, Network), for places where GitHub is hard to
//! reach. It goes in the process environment at start, where ureq (the project list,
//! the launcher's updates, release notes), Git and Cargo all read it.
//!
//! The address has no user name or password, so none can reach a log or a report;
//! a proxy the player set in the environment themselves is scrubbed from reports
//! (`private_values`).

/// The environment variables that name a proxy, upper and lower case: curl (Git)
/// reads only the lower-case `http_proxy`.
const VARIABLES: [&str; 6] = [
    "ALL_PROXY",
    "all_proxy",
    "HTTPS_PROXY",
    "https_proxy",
    "HTTP_PROXY",
    "http_proxy",
];

/// Whether a port is written out. `Url::port` leaves out the scheme's own one, 80.
fn has_port(url: &str) -> bool {
    url.trim_end_matches('/')
        .rsplit_once(':')
        .and_then(|(_, port)| port.parse::<u16>().ok())
        .is_some_and(|port| port > 0)
}

/// A plain `http://host:port`, with nothing else: no user, password, path or query.
/// `src/lib/proxy.ts` checks the same in the window.
pub(crate) fn valid(value: &str) -> bool {
    let Ok(url) = url::Url::parse(value) else {
        return false;
    };
    url.scheme() == "http"
        && url.host_str().is_some()
        && has_port(value)
        && url.username().is_empty()
        && url.password().is_none()
        && url.path() == "/"
        && url.query().is_none()
        && url.fragment().is_none()
        && ureq::Proxy::new(value).is_ok()
}

/// Sends what this process and its children (Git, Cargo) download through `proxy`.
/// Empty or not valid: the environment is left as it is. Call it before any thread
/// starts, since other threads may read the environment.
pub(crate) fn apply(proxy: &str) {
    let proxy = proxy.trim();
    if !valid(proxy) {
        return;
    }
    for key in VARIABLES {
        std::env::set_var(key, proxy);
    }
}

/// The proxy addresses in the environment, and any user name and password in them,
/// for `crate::fix::report::scrub`: they must not reach a problem report or a saved log.
pub(crate) fn private_values() -> Vec<String> {
    let mut out = Vec::new();
    for key in VARIABLES {
        let Ok(value) = std::env::var(key) else {
            continue;
        };
        let value = value.trim().to_string();
        if value.is_empty() {
            continue;
        }
        if let Ok(url) = url::Url::parse(&value) {
            if !url.username().is_empty() {
                out.push(url.username().to_string());
            }
            if let Some(password) = url.password() {
                out.push(password.to_string());
            }
            if let Some(host) = url.host_str() {
                out.push(host.to_string());
            }
        }
        out.push(value);
    }
    out.sort();
    out.dedup();
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn address_requires_plain_http_host_and_port() {
        assert!(valid("http://127.0.0.1:7890"));
        assert!(valid("http://127.0.0.1:7890/"));
        assert!(valid("http://proxy.example:80"));
        assert!(valid("http://[::1]:80"));
        assert!(!valid("http://[::1]"));
        assert!(!valid("http://localhost:0"));
        assert!(!valid("http://localhost:65536"));
        assert!(!valid("http://user:pass@localhost:7890"));
        assert!(!valid("http://user@localhost:7890"));
        assert!(!valid("https://localhost:7890"));
        assert!(!valid("socks5://localhost:7890"));
        assert!(!valid("http://localhost:7890/path"));
        assert!(!valid("http://localhost:7890?a=b"));
        assert!(!valid("http://localhost"));
        assert!(!valid(""));
    }

    /// Sets the environment, so it runs again in its own process.
    #[test]
    fn downloads_go_through_the_proxy() {
        use std::io::{Read, Write};
        const OWN: &str = "ROMEVI_TEST_PROXY_PROCESS";
        if std::env::var_os(OWN).is_none() {
            let output = std::process::Command::new(std::env::current_exe().unwrap())
                .env(OWN, "1")
                .env_remove("GIT_ALLOW_PROTOCOL")
                .args([
                    "--exact",
                    "net::proxy::tests::downloads_go_through_the_proxy",
                    "--nocapture",
                ])
                .output()
                .unwrap();
            let stdout = String::from_utf8_lossy(&output.stdout);
            assert!(
                output.status.success() && stdout.contains("1 passed"),
                "{stdout}\n{}",
                String::from_utf8_lossy(&output.stderr)
            );
            return;
        }
        /// Enough of a request to read its first line.
        const REQUEST_BUFFER: usize = 2048;
        /// How long the test waits for a request to reach the proxy.
        const PROXY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(20);
        let server = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", server.local_addr().unwrap());
        apply(&address);
        assert!(private_values().contains(&address));
        let (seen, requests) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for client in server.incoming() {
                let mut client = client.unwrap();
                let mut bytes = [0; REQUEST_BUFFER];
                let read = client.read(&mut bytes).unwrap_or(0);
                let text = String::from_utf8_lossy(&bytes[..read]).into_owned();
                let _ = seen.send(text.lines().next().unwrap_or_default().to_owned());
                let _ = client.write_all(b"HTTP/1.1 502 Bad Gateway\r\nContent-Length: 0\r\n\r\n");
            }
        });
        // Names that do not exist: only the proxy can be asked for them.
        let asked = |host: &str| {
            let request = requests
                .recv_timeout(PROXY_TIMEOUT)
                .unwrap_or_else(|_| panic!("the proxy was not asked for {host}"));
            assert!(request.contains(host), "{request}");
            while requests.try_recv().is_ok() {}
        };
        assert!(ureq::get("https://list.invalid/projects.json")
            .call()
            .is_err());
        asked("list.invalid");
        let git = std::process::Command::new("git")
            .args(["ls-remote", "https://git.invalid/a/b"])
            .env("GIT_TERMINAL_PROMPT", "0")
            .output()
            .unwrap();
        assert!(!git.status.success());
        asked("git.invalid");

        // Neither the address nor a password set by the player reaches a report.
        std::env::set_var("all_proxy", "http://bob:hunter2@proxy.example:3128");
        let private = crate::fix::report::private_text(std::path::Path::new("workspace"), []);
        let line = format!("via {address} and http://bob:hunter2@proxy.example:3128");
        let scrubbed = crate::fix::report::scrub(&line, &private);
        for secret in [address.as_str(), "hunter2", "bob", "proxy.example"] {
            assert!(!scrubbed.contains(secret), "{scrubbed}");
        }
    }
}
