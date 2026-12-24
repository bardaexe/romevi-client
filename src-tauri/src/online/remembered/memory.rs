// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What was last heard, by what it is ([`Kind`]), and what the portal's events change in it.
//! Nothing here knows a clock, the network or a file.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Conversations whose messages are kept: the ones read last.
const THREADS: usize = 20;
/// Messages kept of each: as many as the portal answers at once.
const MESSAGES: usize = 50;

/// Milliseconds in a second.
const SECOND: u64 = 1000;
/// Who is online, who plays where and how many play: asked again after this long, in
/// milliseconds. Two pages that ask at once get one answer.
const STATES_FRESH: u64 = 10 * SECOND;
/// What the portal's events keep current is asked for again after this long anyway, in
/// milliseconds: what the player reads in a browser is not told.
const TOLD_FRESH: u64 = 600 * SECOND;
/// A conversation's messages: a deleted one is not told, so they are asked for at nearly every
/// opening.
const THREAD_FRESH: u64 = 30 * SECOND;

/// One thing that is remembered.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Kind {
    Friends,
    Conversations,
    /// A conversation with its latest messages, by its id.
    Thread(String),
    Tickets,
    /// The player's own profile.
    Profile,
    /// The public server list, of no account.
    Servers,
}

const THREAD: &str = "thread:";

impl Kind {
    pub(crate) fn key(&self) -> String {
        match self {
            Self::Friends => "friends".into(),
            Self::Conversations => "conversations".into(),
            Self::Thread(id) => format!("{THREAD}{id}"),
            Self::Tickets => "tickets".into(),
            Self::Profile => "profile".into(),
            Self::Servers => "servers".into(),
        }
    }

    /// Whether the portal's events say when it changes.
    pub(crate) fn told(&self) -> bool {
        matches!(self, Self::Conversations | Self::Thread(_) | Self::Tickets)
    }

    /// How long it needs no new request, in milliseconds.
    fn fresh_for(&self) -> u64 {
        match self {
            Self::Friends | Self::Profile | Self::Servers => STATES_FRESH,
            Self::Thread(_) => THREAD_FRESH,
            Self::Conversations | Self::Tickets => TOLD_FRESH,
        }
    }
}

/// An answer of the portal's and when it came.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(crate) struct Kept {
    /// In milliseconds since 1970.
    pub at: u64,
    pub value: Value,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct Entry {
    #[serde(flatten)]
    kept: Kept,
    /// The stretch of the portal's events that has kept it current since
    /// ([`crate::online::live::steady`]); none once something changed it unseen.
    #[serde(skip)]
    whole_in: Option<u64>,
}

/// What is remembered for one account, or for everybody.
#[derive(Debug, Default, Serialize, Deserialize)]
pub(super) struct Memory {
    /// The account's id; empty for what is of no account.
    pub(super) who: String,
    entries: BTreeMap<String, Entry>,
}

/// The conversations of a list, and the count of what waits in all of them.
fn count_unread(list: &mut Value) {
    let talks = list["conversations"].as_array();
    let unread: u64 = talks
        .into_iter()
        .flatten()
        .filter_map(|talk| talk["unread"].as_u64())
        .sum();
    list["unread"] = unread.into();
}

impl Memory {
    pub(super) fn of(who: &str) -> Self {
        Self {
            who: who.to_owned(),
            entries: BTreeMap::new(),
        }
    }

    pub(super) fn kept(&self, kind: &Kind) -> Option<&Kept> {
        self.entries.get(&kind.key()).map(|entry| &entry.kept)
    }

    /// What needs no new request at `now`; `steady` is the stretch of events that is heard now.
    pub(super) fn current(&self, kind: &Kind, now: u64, steady: Option<u64>) -> Option<&Value> {
        let entry = self.entries.get(&kind.key())?;
        let whole = entry.whole_in.is_some() && (!kind.told() || entry.whole_in == steady);
        let age = now.checked_sub(entry.kept.at)?;
        (whole && age < kind.fresh_for()).then_some(&entry.kept.value)
    }

    /// Keeps an answer. Whether it differs from the one before.
    pub(super) fn keep(&mut self, kind: &Kind, kept: Kept, whole_in: Option<u64>) -> bool {
        let before = self.entries.insert(
            kind.key(),
            Entry {
                kept: kept.clone(),
                whole_in,
            },
        );
        if matches!(kind, Kind::Thread(_)) {
            while self.threads().count() > THREADS {
                self.drop_oldest_thread();
            }
        }
        before.is_none_or(|before| before.kept.value != kept.value)
    }

    fn threads(&self) -> impl Iterator<Item = (&String, &Entry)> {
        let threads = self.entries.iter();
        threads.filter(|(key, _)| key.starts_with(THREAD))
    }

    fn drop_oldest_thread(&mut self) -> bool {
        let oldest = self.threads().min_by_key(|(_, entry)| entry.kept.at);
        let Some(key) = oldest.map(|(key, _)| key.clone()) else {
            return false;
        };
        self.entries.remove(&key).is_some()
    }

    /// Forgets what is older than `most` milliseconds at `now`, or from after it.
    pub(super) fn forget_old(&mut self, now: u64, most: u64) {
        self.entries.retain(|_, entry| {
            now.checked_sub(entry.kept.at)
                .is_some_and(|age| age <= most)
        });
    }

    /// It is asked for again before it counts as current; until then it is still the last known.
    pub(super) fn outdate(&mut self, kind: &Kind) {
        if let Some(entry) = self.entries.get_mut(&kind.key()) {
            entry.whole_in = None;
        }
    }

    pub(super) fn outdate_threads(&mut self) {
        for (key, entry) in &mut self.entries {
            if key.starts_with(THREAD) {
                entry.whole_in = None;
            }
        }
    }

    pub(super) fn forget(&mut self, kind: &Kind) {
        self.entries.remove(&kind.key());
    }

    fn list(&mut self) -> Option<&mut Value> {
        let entry = self.entries.get_mut(&Kind::Conversations.key())?;
        Some(&mut entry.kept.value)
    }

    /// The conversation is gone, or the player is out of it: nothing of it stays.
    pub(super) fn forget_talk(&mut self, id: &str) {
        self.forget(&Kind::Thread(id.to_owned()));
        if let Some(list) = self.list() {
            if let Some(talks) = list["conversations"].as_array_mut() {
                talks.retain(|talk| talk["id"] != id);
            }
            count_unread(list);
        }
    }

    /// The player has read the conversation.
    pub(super) fn read(&mut self, id: &str) {
        if let Some(list) = self.list() {
            let talks = list["conversations"].as_array_mut();
            for talk in talks.into_iter().flatten().filter(|talk| talk["id"] == id) {
                talk["unread"] = 0.into();
            }
            count_unread(list);
        }
    }

    /// What one of the portal's events changes. Whether it changed anything.
    pub(super) fn happened(&mut self, event: &Value) -> bool {
        let id = event["channel_id"].as_str().unwrap_or_default();
        let thread = Kind::Thread(id.to_owned());
        match event["type"].as_str().unwrap_or_default() {
            "message.new" if event["message"].is_object() => self.said(id, &event["message"]),
            "channel.deleted" | "notification.removed_from_channel" => self.forget_talk(id),
            "ticket_updated" => self.outdate(&Kind::Tickets),
            "message.new"
            | "channel.updated"
            | "member.added"
            | "member.removed"
            | "notification.added_to_channel" => {
                self.outdate(&thread);
                self.outdate(&Kind::Conversations);
            }
            _ => return false,
        }
        true
    }

    /// A new message in the conversation `id`.
    fn said(&mut self, id: &str, message: &Value) {
        let mine = message["user"]["id"] == self.who.as_str();
        let thread = self.entries.get_mut(&Kind::Thread(id.to_owned()).key());
        if let Some(entry) = thread {
            match entry.kept.value["messages"].as_array_mut() {
                Some(messages) => {
                    if !messages.iter().any(|known| known["id"] == message["id"]) {
                        messages.push(message.clone());
                        let too_many = messages.len().saturating_sub(MESSAGES);
                        messages.drain(..too_many);
                    }
                }
                None => entry.whole_in = None,
            }
        }
        let talks = self
            .list()
            .and_then(|list| list["conversations"].as_array_mut());
        let place = talks
            .as_ref()
            .and_then(|talks| talks.iter().position(|talk| talk["id"] == id));
        let (Some(talks), Some(place)) = (talks, place) else {
            // One that is not in the list yet.
            return self.outdate(&Kind::Conversations);
        };
        let mut talk = talks.remove(place);
        if talk["last"]["id"] != message["id"] {
            let waiting = talk["unread"].as_u64().unwrap_or(0);
            talk["unread"] = if mine { 0 } else { waiting + 1 }.into();
            talk["at"] = message["created_at"].clone();
            talk["last"] = message.clone();
        }
        // The list is the most recent first.
        talks.insert(0, talk);
        if let Some(list) = self.list() {
            count_unread(list);
        }
    }

    /// The memory as it is written, of at most `most` bytes: the messages read longest ago go
    /// first, then the largest of the rest. None: nothing is left.
    pub(super) fn within(&mut self, most: usize) -> Option<Vec<u8>> {
        while !self.entries.is_empty() {
            let content = serde_json::to_vec(self).ok()?;
            if content.len() <= most {
                return Some(content);
            }
            if !self.drop_oldest_thread() {
                let size = |entry: &Entry| entry.kept.value.to_string().len();
                let largest = self.entries.iter().max_by_key(|(_, entry)| size(entry));
                let key = largest.map(|(key, _)| key.clone())?;
                self.entries.remove(&key);
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn kept(value: Value) -> Kept {
        Kept { at: 1000, value }
    }

    fn line(id: &str, user: &str) -> Value {
        json!({ "id": id, "text": id, "user": { "id": user }, "created_at": format!("2026-{id}") })
    }

    fn talks() -> Memory {
        let mut memory = Memory::of("me");
        let list = json!({ "conversations": [
            { "id": "one", "last": line("m1", "ana"), "at": "2026-m1", "unread": 2 },
            { "id": "two", "last": null, "at": "2025", "unread": 1 },
        ], "unread": 3 });
        memory.keep(&Kind::Conversations, kept(list), Some(1));
        let thread = json!({ "id": "two", "messages": [line("m0", "me")] });
        memory.keep(&Kind::Thread("two".into()), kept(thread), Some(1));
        memory
    }

    fn list(memory: &Memory) -> Vec<(String, u64)> {
        let list = &memory.kept(&Kind::Conversations).unwrap().value;
        let talks = list["conversations"].as_array().unwrap().iter();
        let read = |talk: &Value| {
            let id = talk["id"].as_str().unwrap().to_owned();
            (id, talk["unread"].as_u64().unwrap())
        };
        let mut read: Vec<_> = talks.map(read).collect();
        read.push(("all".into(), list["unread"].as_u64().unwrap()));
        read
    }

    fn is(entries: &[(&str, u64)]) -> Vec<(String, u64)> {
        let entries = entries.iter();
        entries.map(|(id, n)| ((*id).to_owned(), *n)).collect()
    }

    #[test]
    fn a_new_message_changes_the_list_and_the_conversation() {
        let mut memory = talks();
        let new = |id: &str, user: &str| json!({ "type": "message.new", "channel_id": "two", "message": line(id, user) });
        assert!(memory.happened(&new("m2", "ana")));
        assert_eq!(list(&memory), is(&[("two", 2), ("one", 2), ("all", 4)]));
        // Told twice, it is there once.
        memory.happened(&new("m2", "ana"));
        let thread = &memory.kept(&Kind::Thread("two".into())).unwrap().value;
        assert_eq!(thread["messages"].as_array().unwrap().len(), 2);
        assert_eq!(list(&memory)[0].1, 2);
        // One's own is read.
        memory.happened(&new("m3", "me"));
        assert_eq!(list(&memory), is(&[("two", 0), ("one", 2), ("all", 2)]));
        memory.read("one");
        assert_eq!(list(&memory).last().unwrap().1, 0);
        for number in 0..MESSAGES {
            memory.happened(&new(&format!("n{number}"), "ana"));
        }
        let thread = &memory.kept(&Kind::Thread("two".into())).unwrap().value;
        assert_eq!(thread["messages"].as_array().unwrap().len(), MESSAGES);
        assert_eq!(thread["messages"][0]["id"], "n0");
        assert!(memory
            .current(&Kind::Conversations, 1000, Some(1))
            .is_some());
    }

    #[test]
    fn nothing_stays_of_a_conversation_that_is_deleted() {
        for kind in ["channel.deleted", "notification.removed_from_channel"] {
            let mut memory = talks();
            memory.happened(&json!({ "type": kind, "channel_id": "two" }));
            assert_eq!(list(&memory), is(&[("one", 2), ("all", 2)]));
            assert!(memory.kept(&Kind::Thread("two".into())).is_none());
            assert!(!serde_json::to_string(&memory).unwrap().contains("m0"));
        }
    }

    #[test]
    fn what_an_event_does_not_say_is_asked_for() {
        for event in [
            json!({ "type": "message.new", "channel_id": "two" }),
            json!({ "type": "channel.updated", "channel_id": "two" }),
            json!({ "type": "message.new", "channel_id": "new", "message": line("m2", "ana") }),
        ] {
            let mut memory = talks();
            let current = |memory: &Memory| {
                memory
                    .current(&Kind::Conversations, 1000, Some(1))
                    .is_some()
            };
            assert!(current(&memory));
            assert!(memory.happened(&event));
            assert!(!current(&memory), "{event}");
            assert!(memory.kept(&Kind::Conversations).is_some(), "still shown");
        }
        assert!(!talks().happened(&json!({ "type": "health.check" })));
    }

    #[test]
    fn current_is_only_what_was_heard_of_without_a_gap() {
        let memory = talks();
        let current = |now, steady| memory.current(&Kind::Conversations, now, steady).is_some();
        assert!(current(1000 + TOLD_FRESH - 1, Some(1)));
        assert!(!current(1000 + TOLD_FRESH, Some(1)), "read in a browser");
        assert!(!current(1000, Some(2)), "something was missed");
        assert!(!current(1000, None), "nothing is heard");
        assert!(!current(999, Some(1)), "the clock went back");
        let mut memory = Memory::of("");
        memory.keep(&Kind::Servers, kept(json!([])), Some(0));
        let current = |now| memory.current(&Kind::Servers, now, None).is_some();
        assert!(current(1000 + STATES_FRESH - 1) && !current(1000 + STATES_FRESH));
    }

    #[test]
    fn it_stays_within_its_size_and_the_oldest_messages_go_first() {
        let mut memory = talks();
        let long = "x".repeat(1000);
        for number in 0..30u64 {
            let thread = json!({ "messages": [{ "id": number, "text": long }] });
            let at = 2000 + number;
            memory.keep(
                &Kind::Thread(number.to_string()),
                Kept { at, value: thread },
                None,
            );
        }
        assert_eq!(memory.threads().count(), THREADS);
        assert!(memory.kept(&Kind::Thread("9".into())).is_none());
        let content = memory.within(5000).unwrap();
        assert!(content.len() <= 5000);
        assert!(memory.kept(&Kind::Thread("29".into())).is_some());
        assert!(memory.kept(&Kind::Thread("10".into())).is_none());
        assert!(memory.kept(&Kind::Conversations).is_some());
        assert_eq!(memory.within(10), None);
    }
}
