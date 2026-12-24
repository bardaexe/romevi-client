// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What happens in the player's conversations and tickets, as it happens. The portal keeps one
//! answer open for the launcher (server-sent events); a thread reads it for as long as somebody
//! here listens: the window, the overlay's page, the count of messages in the game. They ask with
//! [`news`], which waits a moment for something to happen; neither page has an address or a token
//! of its own.
//!
//! When the portal restarts, every launcher loses its answer at the same moment. So a lost one is
//! opened again after a random wait, a longer one each time it fails ([`Waits`]); only one that
//! reached its full time is opened again at once.

use std::collections::VecDeque;
use std::io::BufRead;
use std::sync::{Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::account;
use crate::net::http::Http;

/// The open answer: it says something every 25 seconds, so a read that takes longer than this is
/// a connection that is gone.
pub(crate) const EVENTS_HTTP: Http = Http::split(8, 60).redirects(0).proxy_from_env();
/// How long [`news`] waits for something to happen.
const HELD: Duration = Duration::from_secs(20);
/// The answer is given up when nobody asked for this long: longer than a held [`news`].
const LISTENED_FOR: Duration = Duration::from_secs(90);
/// Events kept for a page that asks a little later.
const KEPT: usize = 200;
/// The portal ends an answer after ten minutes; one that lasted nearly that long ended by itself.
const FULL_TIME: Duration = Duration::from_secs(590);
/// An answer open for this long worked: the next failure is a first one.
const WORKED: Duration = Duration::from_secs(60);
/// The first wait after a lost answer is a random part of this; each further one of twice that.
const FIRST_WAIT: Duration = Duration::from_secs(60);
/// The most the waits grow to.
const LONGEST_WAIT: Duration = Duration::from_secs(300);
/// The portal has no room (429, 503): the least wait before asking again.
const NO_ROOM_WAIT: Duration = Duration::from_secs(120);
/// A random part of this before an answer that had its full time is opened again.
const NEXT_WAIT: Duration = Duration::from_secs(2);
/// How often a wait looks whether anybody still listens.
const LOOK: Duration = Duration::from_secs(1);
/// HTTP statuses: too many answers open for this account, or on the portal.
const NO_ROOM: [u16; 2] = [429, 503];

/// One piece of news, as the portal sends it and as the pages get it.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct News {
    /// The place to go on from.
    pub after: String,
    /// The portal's events, handed on as they are.
    pub events: Vec<Value>,
    /// Something may have happened that is not here: read the conversations again.
    pub missed: bool,
    /// The account they are of, for a page that still shows another's. The portal does not say it.
    #[serde(default)]
    pub who: String,
}

#[derive(Default)]
struct Heard {
    /// The account it is about.
    who: String,
    /// The number of the last event.
    last: u64,
    /// Nothing was missed since this number.
    whole_since: u64,
    events: VecDeque<(u64, Value)>,
    /// When somebody last asked.
    asked: Option<Instant>,
    /// The thread that reads the answer runs.
    running: bool,
    /// The answer is open: what happens is heard.
    open: bool,
    /// Counts the times something may have been missed ([`steady`]).
    stretch: u64,
}

impl Heard {
    fn keep(&mut self, event: Value) {
        self.last += 1;
        self.events.push_back((self.last, event));
        if self.events.len() > KEPT {
            if let Some((gone, _)) = self.events.pop_front() {
                self.whole_since = self.whole_since.max(gone);
            }
        }
    }

    /// Whoever listens may have missed something.
    fn start_over(&mut self) {
        self.last += 1;
        self.whole_since = self.last;
        self.events.clear();
        self.stretch += 1;
    }

    /// What came after the place `after`; none without one, which starts here.
    fn since(&self, after: Option<&str>) -> News {
        let place = after.map(|after| after.parse::<u64>().ok());
        let known = place
            .flatten()
            .filter(|place| (self.whole_since..=self.last).contains(place));
        let events = known.map_or_else(Vec::new, |place| {
            let newer = self.events.iter().filter(|(number, _)| *number > place);
            newer.map(|(_, event)| event.clone()).collect()
        });
        News {
            after: self.last.to_string(),
            events,
            missed: place.is_some() && known.is_none(),
            who: self.who.clone(),
        }
    }

    fn listened_to(&self) -> bool {
        self.asked.is_some_and(|at| at.elapsed() < LISTENED_FOR)
    }
}

static HEARD: Mutex<Option<Heard>> = Mutex::new(None);
static HAPPENED: Condvar = Condvar::new();
/// Where the portal keeps the answer open, as its list of conversations last said.
static ADDRESS: Mutex<Option<String>> = Mutex::new(None);

fn lock<Held>(held: &Mutex<Held>) -> MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// Does `work` with what was heard.
fn heard<Answer>(work: impl FnOnce(&mut Heard) -> Answer) -> Answer {
    work(lock(&HEARD).get_or_insert_with(Heard::default))
}

/// Remembers the address in the portal's list of conversations. The token goes there: only over
/// TLS, or to the portal itself (a developer's own).
pub(super) fn learn_address(conversations: &Value) {
    let Some(address) = conversations["events_url"].as_str() else {
        return;
    };
    if address.starts_with("https://") || address.starts_with(&crate::core::brand::portal_url()) {
        *lock(&ADDRESS) = Some(address.to_owned());
    }
}

/// Somebody listens as `who`: the answer is read from now on.
fn listen(who: &str) {
    let start = heard(|heard| {
        if heard.who != who {
            who.clone_into(&mut heard.who);
            heard.start_over();
            HAPPENED.notify_all();
        }
        heard.asked = Some(Instant::now());
        !std::mem::replace(&mut heard.running, true)
    });
    if start {
        std::thread::spawn(read_on);
    }
}

/// What happened since `after`: at once if something did, else as soon as it does or [`HELD`] is
/// over. None: nobody is signed in.
pub(super) fn news(after: Option<&str>) -> Option<News> {
    let who = account::current()?.id;
    listen(&who);
    let until = Instant::now() + HELD;
    let mut guard = lock(&HEARD);
    loop {
        let news = guard.get_or_insert_with(Heard::default).since(after);
        let left = until.saturating_duration_since(Instant::now());
        if after.is_none() || news.missed || !news.events.is_empty() || left.is_zero() {
            return Some(news);
        }
        guard = HAPPENED
            .wait_timeout(guard, left)
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .0;
    }
}

/// A number that changes whenever something happened, for who only counts. Asking listens.
pub(super) fn mark() -> Option<u64> {
    listen(&account::current()?.id);
    Some(heard(|heard| heard.last))
}

/// The stretch of news heard without a gap until now, and its last number; none while nothing is
/// heard. What the portal answered in a stretch is current for as long as that lasts
/// ([`super::remembered`]).
pub(super) fn steady() -> Option<(u64, u64)> {
    heard(|heard| heard.open.then_some((heard.stretch, heard.last)))
}

/// Somebody else is signed in, or nobody: who waits for news hears that at once.
pub(super) fn account_changed() {
    heard(|heard| {
        heard.who.clear();
        heard.start_over();
        heard.open = false;
    });
    HAPPENED.notify_all();
}

/// The player read something here: who counts looks again, and the pages lose nothing.
pub(super) fn read_here() {
    heard(|heard| heard.last += 1);
}

/// How an answer ended.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Ended {
    /// After the time it was open.
    After(Duration),
    /// The portal had no room for it.
    NoRoom,
    /// It never opened.
    Never,
}

/// The waits between two answers.
#[derive(Default)]
struct Waits {
    failed: u32,
}

impl Waits {
    /// How long to wait after an answer `ended`; `part` is random, from 0 to 1.
    fn after(&mut self, ended: Ended, part: f64) -> Duration {
        match ended {
            Ended::After(open) if open >= FULL_TIME => {
                self.failed = 0;
                return NEXT_WAIT.mul_f64(part);
            }
            Ended::After(open) if open >= WORKED => self.failed = 0,
            Ended::NoRoom => {
                return NO_ROOM_WAIT + (LONGEST_WAIT - NO_ROOM_WAIT).mul_f64(part);
            }
            Ended::After(_) | Ended::Never => {}
        }
        let doubled = FIRST_WAIT.saturating_mul(2u32.saturating_pow(self.failed));
        self.failed += 1;
        doubled.min(LONGEST_WAIT).mul_f64(part)
    }
}

/// A random number from 0 to 1.
fn part() -> f64 {
    // Without randomness the longest wait is the safe one.
    super::sign_in::random::<4>().map_or(1.0, |bytes| {
        f64::from(u32::from_le_bytes(bytes)) / f64::from(u32::MAX)
    })
}

/// The account that is listened to, or none (and the thread is over) when nobody is left.
fn wanted() -> Option<String> {
    heard(|heard| {
        if !heard.listened_to() {
            heard.running = false;
            // What happens from now on is not heard.
            heard.start_over();
            return None;
        }
        Some(heard.who.clone())
    })
}

/// Reads the portal's answer, one after the other, while somebody listens.
fn read_on() {
    let mut waits = Waits::default();
    // The place in the portal's news, of one account.
    let mut place: Option<(String, String)> = None;
    while let Some(who) = wanted() {
        if place.as_ref().is_some_and(|(of, _)| *of != who) {
            place = None;
        }
        let ended = open(&who, &mut place);
        let until = Instant::now() + waits.after(ended, part());
        while let Some(left) = until.checked_duration_since(Instant::now()) {
            match wanted() {
                None => return,
                // The next account does not wait for the last one's trouble.
                Some(now) if now != who => break,
                Some(_) => std::thread::sleep(left.min(LOOK)),
            }
        }
    }
}

/// Opens one answer as `who` and hears it to its end.
fn open(who: &str, place: &mut Option<(String, String)>) -> Ended {
    if lock(&ADDRESS).is_none() {
        // The list of conversations says it.
        let _ = super::social::unread();
    }
    let Some(address) = lock(&ADDRESS).clone() else {
        return Ended::Never;
    };
    let Some(token) = account::token() else {
        return Ended::Never;
    };
    let mut ask = EVENTS_HTTP
        .agent()
        .get(&address)
        .set("Authorization", &format!("Bearer {token}"));
    if let Some((_, after)) = place.as_ref() {
        ask = ask.query("after", after);
    }
    let answer = match ask.call() {
        Ok(answer) => answer,
        Err(ureq::Error::Status(status, _)) if NO_ROOM.contains(&status) => return Ended::NoRoom,
        Err(_) => return Ended::Never,
    };
    let opened = Instant::now();
    let portal = crate::core::brand::portal_url();
    let reader = std::io::BufReader::new(answer.into_reader());
    read(reader, |news| {
        // Without a place there is no telling what came before the answer was open.
        let missed = news.as_ref().is_some_and(|news| news.missed) || place.is_none();
        heard(|heard| {
            if heard.who != who || !heard.listened_to() {
                return false;
            }
            if let Some(news) = news {
                if missed {
                    heard.start_over();
                }
                heard.open = true;
                for mut event in news.events {
                    super::social::whole_pictures(&mut event, &portal);
                    super::remembered::here().happened(who, &event);
                    heard.keep(event);
                }
                HAPPENED.notify_all();
                *place = Some((who.to_owned(), news.after));
            }
            true
        })
    });
    heard(|heard| heard.open = false);
    Ended::After(opened.elapsed())
}

/// Reads server-sent events to their end, or until `each` wants no more. A line that only says
/// the connection is there is no news.
fn read(reader: impl BufRead, mut each: impl FnMut(Option<News>) -> bool) {
    for line in reader.lines().map_while(Result::ok) {
        let news = line
            .strip_prefix("data:")
            .and_then(|data| serde_json::from_str(data).ok());
        if !each(news) {
            return;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(number: u64) -> Value {
        json!({ "type": "message.new", "channel_id": number.to_string() })
    }

    #[test]
    fn a_page_hears_everything_once_and_is_told_when_it_did_not() {
        let mut heard = Heard::default();
        let start = heard.since(None);
        assert_eq!((start.after.as_str(), start.missed), ("0", false));
        heard.keep(event(1));
        heard.keep(event(2));
        let both = heard.since(Some(&start.after));
        assert_eq!(both.events, [event(1), event(2)]);
        assert_eq!(heard.since(Some("1")).events, [event(2)]);
        let nothing = heard.since(Some(&both.after));
        assert!(nothing.events.is_empty() && !nothing.missed);
        // The portal said something may be missing, or the page's place is none of ours.
        heard.start_over();
        for place in [both.after.as_str(), "99", "x"] {
            let news = heard.since(Some(place));
            assert!(news.missed && news.events.is_empty(), "{place}");
            assert!(!heard.since(Some(&news.after)).missed);
        }
    }

    #[test]
    fn a_stretch_ends_where_something_may_be_missed() {
        let mut heard = Heard::default();
        heard.keep(event(1));
        assert_eq!(heard.stretch, 0);
        heard.start_over();
        assert_eq!(heard.stretch, 1);
        // The portal's own words name no account.
        let news = r#"{"after":"r.1","events":[],"missed":false}"#;
        assert_eq!(serde_json::from_str::<News>(news).unwrap().who, "");
        heard.who = "me".into();
        assert_eq!(heard.since(None).who, "me");
    }

    #[test]
    fn a_page_too_late_for_what_is_kept_missed_something() {
        let mut heard = Heard::default();
        let kept = u64::try_from(KEPT).unwrap();
        (1..=kept).for_each(|number| heard.keep(event(number)));
        assert_eq!(heard.since(Some("0")).events.len(), KEPT);
        heard.keep(event(kept + 1));
        assert!(heard.since(Some("0")).missed);
        assert_eq!(heard.since(Some("1")).events.len(), KEPT);
    }

    #[test]
    fn the_waits_spread_and_grow() {
        let mut waits = Waits::default();
        let lost = Ended::After(Duration::from_secs(5));
        // Each launcher waits another part of it, so they do not come back together.
        assert_eq!(Waits::default().after(lost, 0.0), Duration::ZERO);
        assert_eq!(Waits::default().after(lost, 0.5), FIRST_WAIT / 2);
        let grown = [60, 120, 240, 300, 300].map(Duration::from_secs);
        assert_eq!(grown.map(|_| waits.after(lost, 1.0)), grown);
        // One that worked for a while starts anew; one that had its time follows at once.
        assert_eq!(waits.after(Ended::After(WORKED), 1.0), FIRST_WAIT);
        assert_eq!(waits.after(Ended::Never, 1.0), FIRST_WAIT * 2);
        assert_eq!(waits.after(Ended::After(FULL_TIME), 1.0), NEXT_WAIT);
        assert_eq!(waits.after(Ended::NoRoom, 0.0), NO_ROOM_WAIT);
        assert_eq!(waits.after(Ended::NoRoom, 1.0), LONGEST_WAIT);
        waits.failed = u32::MAX - 1;
        assert_eq!(waits.after(lost, 1.0), LONGEST_WAIT);
    }

    #[test]
    fn the_portals_lines_are_read_until_nobody_listens() {
        let text = "data: {\"after\":\"r.1\",\"events\":[],\"missed\":false}\n\n:\n\n\
                    data: {\"after\":\"r.2\",\"events\":[{\"type\":\"ticket_updated\"}],\"missed\":true}\n\n";
        let mut places = Vec::new();
        let mut lines = 0;
        read(text.as_bytes(), |news| {
            lines += 1;
            places.extend(news.map(|news| news.after));
            true
        });
        assert_eq!((places.join(" ").as_str(), lines), ("r.1 r.2", 6));
        let mut lines = 0;
        read(text.as_bytes(), |_| {
            lines += 1;
            false
        });
        assert_eq!(lines, 1);
    }

    #[test]
    fn the_token_goes_nowhere_without_tls() {
        for address in ["http://api.example/events", "ftp://x", ""] {
            learn_address(&json!({ "events_url": address }));
            assert_ne!(lock(&ADDRESS).as_deref(), Some(address));
        }
    }
}
