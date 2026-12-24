// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The last known server list, friends, conversations, tickets and own profile, for the window and
//! the overlay alike: they show at once and are asked for again behind it. In memory while the
//! launcher runs, and on disk ([`file`]) for its next start.
//!
//! - What is the player's own is in one file, wrapped for this Windows user, of one account: it
//!   goes when that account signs out here or another one signs in ([`Remembered::account_is`]).
//!   Where the system cannot wrap, it is in memory only.
//! - The portal's events keep it current ([`Memory::happened`]), so what was heard of without a gap
//!   needs no request. [`Flights`] lets one request of a kind out at a time.
//! - No token is in it, nor the address the token is sent to; none of it is ever logged. Joining never
//!   reads it.

mod file;
mod flights;
mod memory;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;

use file::Privacy;
pub(super) use flights::Flights;
use memory::Memory;
pub(super) use memory::{Kept, Kind};

/// The files' folder, in the launcher's own of this Windows user.
const FOLDER: &str = "remembered";
const PRIVATE_FILE: &str = "account.bin";
const PUBLIC_FILE: &str = "public.json";
/// The most the player's own may be, in bytes.
const PRIVATE_MOST: usize = 2 << 20;
/// The most the server list may be, in bytes: as much as the launcher reads of it.
const PUBLIC_MOST: usize = 4 << 20;
/// What the portal did not answer again in this time is forgotten at a start, in milliseconds: seven
/// days.
const KEPT_FOR: u64 = 7 * 24 * 60 * 60 * 1000;
/// How long changes are gathered before they are written.
const WRITE_AFTER: Duration = Duration::from_secs(2);
/// The same answer again is written after this long, in milliseconds: only its time is new.
const SAME_WRITTEN_AFTER: u64 = 5 * 60 * 1000;

/// One of the two memories and its file.
struct Part {
    memory: Memory,
    privacy: Privacy,
    path: PathBuf,
    most: usize,
    /// It is not in the file as it is.
    changed: bool,
    /// When it was written last, in milliseconds since 1970.
    written: u64,
}

impl Part {
    fn new(folder: &Path, privacy: Privacy) -> Self {
        let (name, most) = match privacy {
            Privacy::Sealed => (PRIVATE_FILE, PRIVATE_MOST),
            Privacy::Open => (PUBLIC_FILE, PUBLIC_MOST),
        };
        Self {
            memory: Memory::default(),
            privacy,
            path: folder.join(name),
            most,
            changed: false,
            written: 0,
        }
    }

    /// Takes what the file has for `who`, or drops it.
    fn load(&mut self, who: &str, now: u64) {
        self.memory = match file::read(&self.path, self.privacy, self.most) {
            Some(memory) if memory.who == who => memory,
            Some(_) => {
                file::delete(&self.path);
                Memory::of(who)
            }
            None => Memory::of(who),
        };
        self.memory.forget_old(now, KEPT_FOR);
        self.changed = false;
    }

    fn write(&mut self, now: u64) {
        if std::mem::take(&mut self.changed) {
            file::write(&self.path, self.privacy, &mut self.memory, self.most);
            self.written = now;
        }
    }
}

struct Held {
    private: Part,
    public: Part,
    /// Who is signed in, once it is known; empty: nobody.
    who: Option<String>,
    public_read: bool,
    /// A thread waits to write.
    writing: bool,
}

pub(super) struct Remembered {
    held: Mutex<Held>,
    /// Counts what the player changed: an answer from before a change is not kept as current.
    changes: AtomicU64,
}

/// Now, in milliseconds since 1970.
fn now() -> u64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.map_or(0, |since| {
        u64::try_from(since.as_millis()).unwrap_or(u64::MAX)
    })
}

/// The launcher's own.
pub(super) fn here() -> &'static Remembered {
    static HERE: OnceLock<Remembered> = OnceLock::new();
    HERE.get_or_init(|| {
        // The tests never read or change what the launcher on this PC remembers.
        #[cfg(test)]
        let folder = tests::folder();
        #[cfg(not(test))]
        let folder = super::account::folder();
        Remembered::new(&folder.join(FOLDER))
    })
}

impl Remembered {
    fn new(folder: &Path) -> Self {
        Self {
            held: Mutex::new(Held {
                private: Part::new(folder, Privacy::Sealed),
                public: Part::new(folder, Privacy::Open),
                who: None,
                public_read: false,
                writing: false,
            }),
            changes: AtomicU64::new(0),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Held> {
        self.held
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// `who` is signed in from now on (empty: nobody): what another account left is gone, in memory
    /// and on disk. Whether that is news.
    pub(super) fn account_is(&self, who: &str) -> bool {
        let mut held = self.lock();
        if held.who.as_deref() == Some(who) {
            return false;
        }
        let first = held.who.is_none();
        held.who = Some(who.to_owned());
        if first && !who.is_empty() {
            held.private.load(who, now());
        } else {
            held.private.memory = Memory::of(who);
            held.private.changed = false;
            file::delete(&held.private.path);
        }
        drop(held);
        self.changes.fetch_add(1, Ordering::AcqRel);
        true
    }

    /// Where `kind` is remembered for `who`; none for an account that is not signed in (any more),
    /// or whose id is not known yet.
    fn part<'a>(held: &'a mut Held, who: &str, kind: &Kind) -> Option<&'a mut Part> {
        if *kind == Kind::Servers {
            if !std::mem::replace(&mut held.public_read, true) {
                held.public.load("", now());
            }
            return Some(&mut held.public);
        }
        let known = !who.is_empty() && held.who.as_deref() == Some(who);
        known.then_some(&mut held.private)
    }

    /// The last known of `kind`, however old.
    pub(super) fn last(&self, who: &str, kind: &Kind) -> Option<Kept> {
        let mut held = self.lock();
        let part = Self::part(&mut held, who, kind)?;
        part.memory.kept(kind).cloned()
    }

    /// What needs no request now ([`Memory::current`]).
    pub(super) fn current(&self, who: &str, kind: &Kind, steady: Option<u64>) -> Option<Value> {
        let mut held = self.lock();
        let part = Self::part(&mut held, who, kind)?;
        part.memory.current(kind, now(), steady).cloned()
    }

    /// Counts what the player changed ([`Flights::ask`]).
    pub(super) fn changes(&self) -> u64 {
        self.changes.load(Ordering::Acquire)
    }

    /// Keeps the portal's answer, which came just now. `changes` is [`Self::changes`] from before it
    /// was asked for.
    pub(super) fn keep(
        &'static self,
        who: &str,
        kind: &Kind,
        value: Value,
        whole_in: Option<u64>,
        changes: u64,
    ) {
        let at = now();
        let mut held = self.lock();
        let whole_in = whole_in.filter(|_| self.changes() == changes);
        let Some(part) = Self::part(&mut held, who, kind) else {
            return;
        };
        let changed = part.memory.keep(kind, Kept { at, value }, whole_in);
        if changed || at.saturating_sub(part.written) >= SAME_WRITTEN_AFTER {
            part.changed = true;
            self.write_soon(&mut held);
        }
    }

    /// Changes what is remembered of `who` as `work` says.
    fn change(&'static self, who: &str, work: impl FnOnce(&mut Memory)) {
        let mut held = self.lock();
        if let Some(part) = Self::part(&mut held, who, &Kind::Conversations) {
            work(&mut part.memory);
            part.changed = true;
            self.write_soon(&mut held);
        }
    }

    /// The player changed something at the portal: these are asked for again, and with
    /// `all_threads` every conversation.
    pub(super) fn outdate(&'static self, who: &str, kinds: &[Kind], all_threads: bool) {
        self.changes.fetch_add(1, Ordering::AcqRel);
        self.change(who, |memory| {
            kinds.iter().for_each(|kind| memory.outdate(kind));
            if all_threads {
                memory.outdate_threads();
            }
        });
    }

    /// The portal has `kind` no more.
    pub(super) fn forget(&'static self, who: &str, kind: &Kind) {
        self.change(who, |memory| match kind {
            Kind::Thread(id) => memory.forget_talk(id),
            kind => memory.forget(kind),
        });
    }

    /// The player has read the conversation `id`.
    pub(super) fn read(&'static self, who: &str, id: &str) {
        self.change(who, |memory| memory.read(id));
    }

    /// One of the portal's events for `who`.
    pub(super) fn happened(&'static self, who: &str, event: &Value) {
        self.change(who, |memory| {
            memory.happened(event);
        });
    }

    fn write_soon(&'static self, held: &mut Held) {
        if !std::mem::replace(&mut held.writing, true) {
            std::thread::spawn(|| {
                std::thread::sleep(WRITE_AFTER);
                // Another program of ROME VI may have signed out meanwhile: then this forgets it.
                super::account::current();
                self.write();
            });
        }
    }

    fn write(&self) {
        let now = now();
        let mut held = self.lock();
        held.writing = false;
        held.private.write(now);
        held.public.write(now);
    }
}

/// What a page starts with, before it asked the portal for anything.
#[derive(Debug, Serialize)]
pub(crate) struct Start {
    account: Option<super::account::Account>,
    friends: Option<Kept>,
    conversations: Option<Kept>,
    tickets: Option<Kept>,
    profile: Option<Kept>,
    servers: Option<Kept>,
}

impl Start {
    /// The overlay has no Support.
    pub(crate) fn for_the_overlay(mut self) -> Self {
        self.tickets = None;
        self
    }
}

/// The last known of everything but the conversations' messages. It asks nobody.
pub(crate) fn start() -> Start {
    let account = super::account::current();
    let who = account.as_ref().map_or("", |account| account.id.as_str());
    let last = |kind: Kind| here().last(who, &kind);
    Start {
        friends: last(Kind::Friends),
        conversations: last(Kind::Conversations),
        tickets: last(Kind::Tickets),
        profile: last(Kind::Profile),
        servers: last(Kind::Servers),
        account,
    }
}

#[cfg(test)]
mod tests;
#[cfg(test)]
mod whole_tests;
