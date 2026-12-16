// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! HTTP: the one place a ureq agent is built. Each caller keeps its own settings in an [`Http`]
//! value beside its code (its timeouts, redirects, proxy and user agent); a test
//! (`app/http_agents_tests.rs`, above every area that has one) lists every one of them, so a change to any shows in a review.

use std::time::Duration;

/// How an agent is built.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Http {
    /// To connect.
    pub(crate) connect: Option<Duration>,
    /// To read each part of the answer.
    pub(crate) read: Option<Duration>,
    /// For the whole request.
    pub(crate) total: Option<Duration>,
    /// The redirects followed; `None` keeps ureq's own number.
    pub(crate) redirects: Option<u32>,
    /// Whether the agent itself takes the proxy from the environment.
    pub(crate) proxy_from_env: bool,
    pub(crate) user_agent: &'static str,
}

impl Http {
    /// The whole request within `secs` seconds.
    pub(crate) const fn total(secs: u64) -> Http {
        Http {
            connect: None,
            read: None,
            total: Some(Duration::from_secs(secs)),
            redirects: None,
            proxy_from_env: false,
            user_agent: crate::core::brand::USER_AGENT,
        }
    }

    /// Connecting within `connect` seconds, then each read within `read` seconds.
    pub(crate) const fn split(connect: u64, read: u64) -> Http {
        Http {
            connect: Some(Duration::from_secs(connect)),
            read: Some(Duration::from_secs(read)),
            total: None,
            redirects: None,
            proxy_from_env: false,
            user_agent: crate::core::brand::USER_AGENT,
        }
    }

    /// Connecting within `secs` seconds as well.
    pub(crate) const fn connect(mut self, secs: u64) -> Http {
        self.connect = Some(Duration::from_secs(secs));
        self
    }

    /// At most `count` redirects (0: none).
    pub(crate) const fn redirects(mut self, count: u32) -> Http {
        self.redirects = Some(count);
        self
    }

    /// The agent takes the proxy from the environment.
    pub(crate) const fn proxy_from_env(mut self) -> Http {
        self.proxy_from_env = true;
        self
    }

    /// The builder, for a caller that adds more of its own (a resolver).
    pub(crate) fn builder(self) -> ureq::AgentBuilder {
        let mut builder = ureq::AgentBuilder::new();
        if let Some(connect) = self.connect {
            builder = builder.timeout_connect(connect);
        }
        if let Some(read) = self.read {
            builder = builder.timeout_read(read);
        }
        if let Some(total) = self.total {
            builder = builder.timeout(total);
        }
        if let Some(count) = self.redirects {
            builder = builder.redirects(count);
        }
        if self.proxy_from_env {
            builder = builder.try_proxy_from_env(true);
        }
        builder.user_agent(self.user_agent)
    }

    pub(crate) fn agent(self) -> ureq::Agent {
        self.builder().build()
    }

    /// One line for the list in the test (`app/http_agents_tests.rs`).
    #[cfg(test)]
    pub(crate) fn describe(&self) -> String {
        let secs = |d: Option<Duration>| d.map_or("-".to_owned(), |d| d.as_secs().to_string());
        format!(
            "connect {} read {} total {} redirects {} proxy-env {} agent {}",
            secs(self.connect),
            secs(self.read),
            secs(self.total),
            self.redirects.map_or("-".to_owned(), |n| n.to_string()),
            self.proxy_from_env,
            if self.user_agent == crate::core::brand::USER_AGENT {
                "launcher"
            } else {
                self.user_agent
            },
        )
    }
}
