// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! GitHub's REST API (`api.github.com`) and its rate limit.
//!
//! Without a token the API answers 60 requests an hour per IP address, and that hour is shared by
//! everything on the address: other programs, other PCs behind the same router, a whole school
//! or carrier network behind one address. So the launcher asks the API as little as it can (its
//! own update check reads a release asset from `github.com` first, see `updater.rs`), and every
//! API call goes through [`get`], which:
//!
//! - sends the last answer's `ETag` as `If-None-Match`: GitHub does not count a `304 Not
//!   Modified` against the limit, and the remembered answer is used;
//! - stops asking once GitHub says the limit is reached (`x-ratelimit-remaining: 0`, a 403 or 429
//!   with `retry-after` or `x-ratelimit-reset`) until the time GitHub gives, instead of trying
//!   again: a call in that time fails at once with [`Error::Limited`].

use std::collections::HashMap;
use std::io::Read;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

/// GitHub's API: the whole request within 20 s, no redirects.
pub(crate) const API_HTTP: crate::net::http::Http = crate::net::http::Http::total(20).redirects(0);

/// How long a limit without a time of its own lasts (a 429 or a "secondary" limit).
const DEFAULT_WAIT: u64 = 60;
/// The longest wait believed: GitHub's window is an hour, and a clock that is wrong on this PC
/// must not stop the launcher asking for longer.
const MAX_WAIT: u64 = 60 * 60;
/// Answers remembered for their `ETag`; the oldest go first.
const MAX_CACHED: usize = 32;
/// The most bytes of an error answer read for what it says about a limit.
const MAX_ERROR_BODY: u64 = 64 * 1024;

/// HTTP 304 Not Modified: the answer remembered for its `ETag` still stands.
const HTTP_NOT_MODIFIED: u16 = 304;
/// HTTP 403 Forbidden: a rate limit, or a private or blocked repository.
const HTTP_FORBIDDEN: u16 = 403;
/// HTTP 429 Too Many Requests.
const HTTP_TOO_MANY_REQUESTS: u16 = 429;
/// The HTTP statuses of a success.
const HTTP_SUCCESS: std::ops::Range<u16> = 200..300;
/// The HTTP statuses of a success or a redirect: not an error.
const HTTP_NOT_AN_ERROR: std::ops::Range<u16> = 200..400;

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Error {
    /// GitHub is limiting requests from this network until this time (Unix seconds).
    Limited(u64),
    /// Any other answer that is not a success (404, 422…).
    Status(u16),
    /// The answer is longer than the caller takes.
    TooLarge,
    /// The request did not get an answer, or the answer could not be read.
    Other(String),
}

/// Until when (Unix seconds) the API is not asked again; 0 when it may be.
static LIMITED_UNTIL: Mutex<u64> = Mutex::new(0);

struct Cached {
    etag: String,
    body: Vec<u8>,
    order: u64,
}

fn cache() -> &'static Mutex<(u64, HashMap<String, Cached>)> {
    static CACHE: OnceLock<Mutex<(u64, HashMap<String, Cached>)>> = OnceLock::new();
    CACHE.get_or_init(Default::default)
}

pub(crate) fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

/// The time (Unix seconds) until which GitHub limits requests from this network, if it still does.
pub(crate) fn limited_until() -> Option<u64> {
    let until = *LIMITED_UNTIL.lock().unwrap();
    (until > now()).then_some(until)
}

fn limit_until(until: u64) {
    let mut limited = LIMITED_UNTIL.lock().unwrap();
    *limited = (*limited).max(until);
}

/// When a response says the limit is reached, the time it lasts until (Unix seconds).
///
/// `retry-after` (seconds) wins; then `x-ratelimit-reset` when `x-ratelimit-remaining` is 0. A
/// 429, or a 403 whose text speaks of a rate limit, without either waits [`DEFAULT_WAIT`]. A
/// 403 for anything else (a private repository, a block) is not a limit.
pub(crate) fn limit_of(
    status: u16,
    header: impl Fn(&str) -> Option<String>,
    body: &str,
    now: u64,
) -> Option<u64> {
    let number = |name: &str| header(name).and_then(|value| value.trim().parse::<u64>().ok());
    let clamp = |until: u64| until.clamp(now + 1, now + MAX_WAIT);
    if matches!(status, HTTP_FORBIDDEN | HTTP_TOO_MANY_REQUESTS) {
        if let Some(seconds) = number("retry-after") {
            return Some(clamp(now + seconds));
        }
    }
    let spent = number("x-ratelimit-remaining") == Some(0);
    if spent
        && (matches!(status, HTTP_FORBIDDEN | HTTP_TOO_MANY_REQUESTS)
            || HTTP_NOT_AN_ERROR.contains(&status))
    {
        return Some(clamp(
            number("x-ratelimit-reset").unwrap_or(now + DEFAULT_WAIT),
        ));
    }
    let said = body.to_ascii_lowercase().contains("rate limit");
    (status == HTTP_TOO_MANY_REQUESTS || (status == HTTP_FORBIDDEN && said))
        .then(|| clamp(now + DEFAULT_WAIT))
}

fn agent() -> ureq::Agent {
    API_HTTP.agent()
}

/// Reads at most `max_bytes` of a body; a longer one is an error.
fn body_of(response: ureq::Response, max_bytes: u64) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(max_bytes + 1)
        .read_to_end(&mut bytes)
        .map_err(|error| Error::Other(error.to_string()))?;
    if bytes.len() as u64 > max_bytes {
        return Err(Error::TooLarge);
    }
    Ok(bytes)
}

/// The body of a GET to the API, at most `max_bytes` long; see the module notes.
pub(crate) fn get(url: &str, max_bytes: u64) -> Result<Vec<u8>, Error> {
    if let Some(until) = limited_until() {
        return Err(Error::Limited(until));
    }
    let etag = cache()
        .lock()
        .unwrap()
        .1
        .get(url)
        .map(|cached| cached.etag.clone());
    let mut request = agent()
        .get(url)
        .set("Accept", "application/vnd.github+json")
        .set("X-GitHub-Api-Version", "2022-11-28");
    if let Some(etag) = &etag {
        request = request.set("If-None-Match", etag);
    }
    match request.call() {
        Ok(response) => {
            let header = |name: &str| response.header(name).map(str::to_owned);
            // The last request this hour: it succeeds, and the next waits for the reset.
            if let Some(until) = limit_of(response.status(), header, "", now()) {
                limit_until(until);
            }
            if response.status() == HTTP_NOT_MODIFIED {
                return cache()
                    .lock()
                    .unwrap()
                    .1
                    .get(url)
                    .map(|cached| cached.body.clone())
                    .ok_or(Error::Status(HTTP_NOT_MODIFIED));
            }
            if !HTTP_SUCCESS.contains(&response.status()) {
                return Err(Error::Status(response.status()));
            }
            let etag = response.header("ETag").map(str::to_owned);
            let body = body_of(response, max_bytes)?;
            if let Some(etag) = etag {
                let mut cache = cache().lock().unwrap();
                let (counter, entries) = &mut *cache;
                *counter += 1;
                if entries.len() >= MAX_CACHED && !entries.contains_key(url) {
                    let oldest = entries
                        .iter()
                        .min_by_key(|(_, cached)| cached.order)
                        .map(|(key, _)| key.clone());
                    if let Some(oldest) = oldest {
                        entries.remove(&oldest);
                    }
                }
                entries.insert(
                    url.to_owned(),
                    Cached {
                        etag,
                        body: body.clone(),
                        order: *counter,
                    },
                );
            }
            Ok(body)
        }
        Err(ureq::Error::Status(HTTP_NOT_MODIFIED, _)) => cache()
            .lock()
            .unwrap()
            .1
            .get(url)
            .map(|cached| cached.body.clone())
            .ok_or(Error::Status(HTTP_NOT_MODIFIED)),
        Err(ureq::Error::Status(status, response)) => {
            let headers: Vec<(String, String)> =
                ["retry-after", "x-ratelimit-remaining", "x-ratelimit-reset"]
                    .iter()
                    .filter_map(|name| {
                        response
                            .header(name)
                            .map(|v| (name.to_string(), v.to_owned()))
                    })
                    .collect();
            let text = body_of(response, MAX_ERROR_BODY)
                .map(|bytes| String::from_utf8_lossy(&bytes).into_owned())
                .unwrap_or_default();
            let header = |name: &str| {
                headers
                    .iter()
                    .find(|(key, _)| key == name)
                    .map(|(_, value)| value.clone())
            };
            match limit_of(status, header, &text, now()) {
                Some(until) => {
                    limit_until(until);
                    Err(Error::Limited(until))
                }
                None => Err(Error::Status(status)),
            }
        }
        Err(error) => Err(Error::Other(error.to_string())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn headers<'a>(pairs: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| value.to_string())
        }
    }

    #[test]
    fn a_spent_hour_waits_for_github_s_reset() {
        let now = 1_000_000;
        let reset = (now + 1200).to_string();
        let spent = [
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", reset.as_str()),
        ];
        assert_eq!(limit_of(403, headers(&spent), "", now), Some(now + 1200));
        assert_eq!(limit_of(429, headers(&spent), "", now), Some(now + 1200));
        // The answer that spends the last request succeeds, and the next one waits.
        assert_eq!(limit_of(200, headers(&spent), "", now), Some(now + 1200));
    }

    #[test]
    fn retry_after_wins_and_waits_are_bounded() {
        let now = 1_000_000;
        let both = [
            ("retry-after", "30"),
            ("x-ratelimit-remaining", "0"),
            ("x-ratelimit-reset", "5"),
        ];
        assert_eq!(limit_of(403, headers(&both), "", now), Some(now + 30));
        // A reset in the past or days away (a wrong clock) is held to a second to an hour.
        let past = [("x-ratelimit-remaining", "0"), ("x-ratelimit-reset", "5")];
        assert_eq!(limit_of(403, headers(&past), "", now), Some(now + 1));
        let far = [("retry-after", "999999")];
        assert_eq!(limit_of(429, headers(&far), "", now), Some(now + MAX_WAIT));
    }

    #[test]
    fn only_a_rate_limit_is_a_limit() {
        let now = 1_000_000;
        assert_eq!(
            limit_of(429, headers(&[]), "", now),
            Some(now + DEFAULT_WAIT)
        );
        assert_eq!(
            limit_of(
                403,
                headers(&[]),
                "{\"message\":\"API rate limit exceeded for 1.2.3.4.\"}",
                now
            ),
            Some(now + DEFAULT_WAIT)
        );
        // A refusal for another reason, and answers with requests left, are not.
        assert_eq!(
            limit_of(403, headers(&[]), "Resource not accessible", now),
            None
        );
        let left = [
            ("x-ratelimit-remaining", "12"),
            ("x-ratelimit-reset", "2000000"),
        ];
        assert_eq!(limit_of(403, headers(&left), "", now), None);
        assert_eq!(limit_of(200, headers(&left), "", now), None);
        assert_eq!(limit_of(404, headers(&[]), "", now), None);
    }
}
