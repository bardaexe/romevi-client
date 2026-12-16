// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! actiVIty (activity.wtf): what its API says about a build beyond the list, and a build's
//! recent repository activity.
//! The key goes in a header, never in a link, so no error message or log carries it.

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::core::brand;

/// What actiVIty says about one build, beside the name, frame rate and cards the list keeps.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) struct BuildInfo {
    /// actiVIty's id for the build, for its activity feed.
    pub id: String,
    pub author: Option<String>,
    pub rank: Option<u64>,
    /// 0 to 100; None when actiVIty has too little measured data to score it (not zero).
    pub score: Option<f64>,
    /// The change since actiVIty's last scoring, when it says.
    pub score_delta: Option<f64>,
    /// `high`, `medium` or `low`.
    pub confidence: Option<String>,
    /// How much of the score is measured, 0 to 1.
    pub coverage: Option<f64>,
    /// actiVIty's word for how far it is, such as `Playable`.
    pub status: Option<String>,
    /// The system it is for, as actiVIty writes it (`windows`, ...).
    pub os: Option<String>,
    /// The card the frame rate was measured on.
    pub bench_gpu: Option<String>,
    /// Measured on actiVIty's own reference PC.
    pub reference_rig: bool,
    /// Repository events (commits, releases, tags, forks) in the last 7 days.
    pub events_7d: Option<u64>,
    /// The newest repository event, UTC (RFC 3339).
    pub last_event_at: Option<String>,
    /// When actiVIty last updated the build, UTC (RFC 3339).
    pub updated_at: Option<String>,
}

fn text(value: &serde_json::Value) -> Option<String> {
    value
        .as_str()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

/// One repository event of a build: a commit, release, tag or fork.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Event {
    pub kind: String,
    pub title: String,
    pub actor: Option<String>,
    /// UTC (RFC 3339).
    pub created_at: String,
    /// The time is actiVIty's estimate.
    pub time_is_estimate: bool,
    /// The commit or release on its host.
    pub source_url: Option<String>,
    /// The event's page on actiVIty.
    pub url: Option<String>,
}

/// A build's newest events and the page that lists them all on actiVIty.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Feed {
    pub events: Vec<Event>,
    pub url: Option<String>,
}

fn https(value: &serde_json::Value) -> Option<String> {
    text(value).filter(|url| url.starts_with("https://"))
}

/// The events in actiVIty's `/activity` answer: a list, or an object holding it.
pub(crate) fn parse_feed(body: &serde_json::Value) -> Feed {
    let items = body
        .as_array()
        .or_else(|| body["events"].as_array())
        .or_else(|| body["activity"].as_array())
        .or_else(|| body["items"].as_array())
        .or_else(|| body["data"].as_array());
    let events = items
        .map(|items| {
            items
                .iter()
                .filter_map(|event| {
                    Some(Event {
                        kind: text(&event["kind"])?.to_ascii_lowercase(),
                        title: crate::core::text::clean_text(
                            &text(&event["title"]).unwrap_or_default(),
                        ),
                        actor: text(&event["actor"]),
                        created_at: text(&event["createdAt"])?,
                        time_is_estimate: event["timeIsEstimate"].as_bool() == Some(true),
                        source_url: https(&event["sourceUrl"]),
                        url: https(&event["url"]),
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    Feed {
        events,
        url: https(&body["url"]),
    }
}

/// The longest actiVIty build id taken, in bytes.
const MAX_ID_LEN: usize = 100;

/// An actiVIty build id: letters, digits, `-`, `_` and `.`, as its pages use.
fn plain_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= MAX_ID_LEN
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))
}

/// Answers kept a few minutes: every player shares the key's 120 requests a minute, and the
/// data changes every few minutes at most.
static CACHE: Mutex<Option<HashMap<String, (Instant, Feed)>>> = Mutex::new(None);
/// How long an answer is kept.
const KEEP: Duration = Duration::from_secs(300);
/// The most events asked for, as the query's text.
const FEED_LIMIT: &str = "10";
/// How long asking actiVIty may take.
const FEED_TIMEOUT: Duration = Duration::from_secs(20);

/// A build's newest events, at most 10.
pub(crate) fn feed(id: &str) -> Result<Feed, String> {
    if !plain_id(id) {
        return Err("unavailable".into());
    }
    if let Some((at, feed)) = CACHE.lock().unwrap().as_ref().and_then(|c| c.get(id)) {
        if at.elapsed() < KEEP {
            return Ok(feed.clone());
        }
    }
    let key = brand::activity_key().ok_or("unavailable")?;
    let name = brand::ACTIVITY_NAME;
    let body: serde_json::Value = ureq::get(brand::ACTIVITY_FEED)
        .query("build", id)
        .query("limit", FEED_LIMIT)
        .set("User-Agent", brand::USER_AGENT)
        .set("X-API-Key", &key)
        .timeout(FEED_TIMEOUT)
        .call()
        .map_err(|error| {
            let error = match error {
                ureq::Error::Status(code, _) => format!("HTTP {code}"),
                other => other.kind().to_string(),
            };
            msg!("{name} could not be reached: {error}.")
        })?
        .into_json()
        .map_err(|error| msg!("{name} sent something unreadable: {error}."))?;
    let feed = parse_feed(&body);
    CACHE
        .lock()
        .unwrap()
        .get_or_insert_with(HashMap::new)
        .insert(id.to_owned(), (Instant::now(), feed.clone()));
    Ok(feed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn feed_reads_events_and_drops_unplain_links() {
        let body = serde_json::json!({ "events": [
            { "id": "1", "kind": "release", "title": "v0.4.1", "actor": "skuza-oss",
              "createdAt": "2026-12-09T08:12:00Z", "timeIsEstimate": false,
              "build": { "id": "vodka" },
              "sourceUrl": "https://github.com/a/b/releases/tag/v0.4.1",
              "url": "https://activity.wtf/activity?build=vodka" },
            { "id": "2", "kind": "commit", "title": "Fix", "createdAt": "2026-12-08T00:00:00Z",
              "timeIsEstimate": true, "sourceUrl": "javascript:alert(1)" },
            { "id": "3", "title": "no kind" }
        ], "nextBefore": "x", "url": "https://activity.wtf/activity?build=vodka" });
        let feed = parse_feed(&body);
        assert_eq!(feed.events.len(), 2);
        assert_eq!(feed.events[0].kind, "release");
        assert_eq!(feed.events[0].title, "v0.4.1");
        assert!(feed.events[1].time_is_estimate);
        assert_eq!(feed.events[1].source_url, None);
        assert_eq!(
            feed.url.as_deref(),
            Some("https://activity.wtf/activity?build=vodka")
        );
    }

    #[test]
    fn only_plain_ids_are_asked_for() {
        assert!(plain_id("vodka"));
        assert!(plain_id("a-b_c.1"));
        assert!(!plain_id(""));
        assert!(!plain_id("a/../b"));
        assert!(!plain_id("a?key=x"));
    }
}
