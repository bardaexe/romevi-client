// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Where a download comes from.

use std::time::Duration;

use super::no_connection;

/// HTTP: a part of the file, as asked.
const PARTIAL: u16 = 206;
/// HTTP: too many requests, asked too slowly, and the first of the server's own failures.
const TOO_MANY: u16 = 429;
const TOO_SLOW: u16 = 408;
/// HTTP: the file ends before the byte asked for.
const NO_MORE: u16 = 416;
const SERVER_FAILS: u16 = 500;
/// How long is waited when a server asks to wait without saying how long, and at most, in seconds.
const WAIT: u64 = 60;
const WAIT_MOST: u64 = 3600;

/// Why a try brought nothing.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Miss {
    /// The network or the server is away for now.
    Away(String),
    /// The server asks to wait this long.
    Wait(String, Duration),
    /// The server does not give the file: a new link may help, a few times.
    Refused(String),
    /// The file has no more than what is there.
    NoMore,
    /// No other try can help.
    Never(String),
}

pub(crate) trait Source: Send + Sync {
    /// An answer with the file from byte `from` on, over a connection of its own. A server that
    /// cannot begin there begins at 0.
    fn open(&self, from: u64) -> Result<ureq::Response, Miss>;
}

/// A file at an address that stays.
pub(crate) struct Plain {
    pub url: String,
    /// Makes the agent, anew for each connection.
    pub agent: fn() -> ureq::Agent,
    /// The words for an answer that is an error.
    pub explain: fn(ureq::Error) -> String,
}

impl Source for Plain {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        get(&(self.agent)(), &self.url, from).map_err(|error| match miss_of(error, self.explain) {
            // The address stays, and so does the answer.
            Miss::Refused(why) => Miss::Never(why),
            miss => miss,
        })
    }
}

/// Asks for `url` from byte `from` on.
pub(crate) fn get(
    agent: &ureq::Agent,
    url: &str,
    from: u64,
) -> Result<ureq::Response, Box<ureq::Error>> {
    let request = agent.get(url);
    let request = match from {
        0 => request,
        from => request.set("Range", &format!("bytes={from}-")),
    };
    request.call().map_err(Box::new)
}

/// What an error means for the next try. `explain` words what the server answered.
pub(crate) fn miss_of(error: Box<ureq::Error>, explain: impl Fn(ureq::Error) -> String) -> Miss {
    match *error {
        ureq::Error::Status(TOO_MANY, answer) => {
            let wait = (answer.header("retry-after"))
                .and_then(|value| value.trim().parse().ok())
                .unwrap_or(WAIT)
                .clamp(1, WAIT_MOST);
            Miss::Wait(
                explain(ureq::Error::Status(TOO_MANY, answer)),
                Duration::from_secs(wait),
            )
        }
        ureq::Error::Status(status, answer) if status == TOO_SLOW || status >= SERVER_FAILS => {
            Miss::Away(explain(ureq::Error::Status(status, answer)))
        }
        ureq::Error::Status(NO_MORE, _) => Miss::NoMore,
        error @ ureq::Error::Status(..) => Miss::Refused(explain(error)),
        // An address the launcher does not open stays one.
        ureq::Error::Transport(error)
            if matches!(
                error.kind(),
                ureq::ErrorKind::InvalidUrl | ureq::ErrorKind::UnknownScheme
            ) || error.to_string().contains("private network address") =>
        {
            Miss::Never(explain(ureq::Error::Transport(error)))
        }
        ureq::Error::Transport(_) => Miss::Away(no_connection()),
    }
}

/// The byte an answer begins at, and the whole file's size when it says so.
pub(super) fn range_of(answer: &ureq::Response, asked: u64) -> (u64, Option<u64>) {
    let number = |text: &str| text.trim().parse::<u64>().ok();
    if answer.status() == PARTIAL {
        // `bytes 100-199/200`
        let range = answer.header("content-range").unwrap_or_default();
        let (part, size) = range.rsplit_once('/').unwrap_or((range, "*"));
        let from = (part.trim().strip_prefix("bytes"))
            .and_then(|part| part.split('-').next())
            .and_then(number);
        // One that does not say where it begins is not trusted to begin where it was asked to.
        return (from.unwrap_or(asked + 1), number(size));
    }
    (0, answer.header("content-length").and_then(number))
}
