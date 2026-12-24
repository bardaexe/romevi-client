// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Starts of the launcher on a folder of the test's own: each [`Remembered`] is one. Its own
//! writing thread is left out by saying one waits already.

use super::*;
use serde_json::json;

const ANA: &str = "0193b7d2-aaaa-7000-8000-000000000001";
const MARCO: &str = "0193b7d2-aaaa-7000-8000-000000000002";
/// A word only a message has.
const SECRET: &str = "see-you-at-the-docks";
/// What the system can wrap for its user; elsewhere nothing private is on disk.
const ON_DISK: bool = cfg!(windows);

/// Where the process of the tests remembers: a launcher of `whole_tests` in its own settings' folder.
pub(super) fn folder() -> PathBuf {
    if std::env::var_os("ROMEVI_TEST_HOME").is_some() {
        return crate::online::account::folder();
    }
    std::env::temp_dir().join(format!("romevi-remembered-{}", std::process::id()))
}

struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("romevi-remembered-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        Self(path)
    }

    /// The launcher starts; it lives as long as the test, as the real one.
    fn start(&self) -> &'static Remembered {
        let launcher = Box::leak(Box::new(Remembered::new(&self.0)));
        launcher.lock().writing = true;
        launcher
    }

    fn private(&self) -> PathBuf {
        self.0.join(PRIVATE_FILE)
    }

    fn public(&self) -> PathBuf {
        self.0.join(PUBLIC_FILE)
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Writes what changed, as the writing thread does.
fn written(launcher: &Remembered) {
    launcher.write();
    launcher.lock().writing = true;
}

fn message(id: &str) -> Value {
    json!({ "id": id, "text": SECRET, "user": { "id": MARCO }, "created_at": "2026-12-24" })
}

fn talk() -> Kind {
    Kind::Thread("one".into())
}

/// Keeps a conversation with one message, the friends and the servers, and writes them.
fn fill(launcher: &'static Remembered, who: &str) {
    let list = json!({ "unread": 1,
        "conversations": [{ "id": "one", "last": message("m1"), "unread": 1 }] });
    let thread = json!({ "id": "one", "messages": [message("m1")] });
    for (kind, value) in [
        (Kind::Conversations, list),
        (talk(), thread),
        (Kind::Friends, json!({ "friends": [] })),
        (Kind::Servers, json!({ "total": 0, "servers": [] })),
    ] {
        launcher.keep(who, &kind, value, Some(1), launcher.changes());
    }
    written(launcher);
}

fn messages(launcher: &Remembered, who: &str) -> usize {
    let thread = launcher.last(who, &talk());
    thread.map_or(0, |kept| {
        kept.value["messages"].as_array().map_or(0, Vec::len)
    })
}

#[test]
fn the_next_start_has_it_at_once_and_offline() {
    let folder = Folder::new("start");
    let first = folder.start();
    assert!(first.account_is(ANA));
    fill(first, ANA);
    let next = folder.start();
    next.account_is(ANA);
    assert_eq!(messages(next, ANA), usize::from(ON_DISK));
    let servers = next.last(ANA, &Kind::Servers).unwrap();
    assert!(servers.at > 0 && servers.value["total"] == 0);
    // It is the last known, never as if it had just been asked for.
    for kind in [Kind::Friends, Kind::Conversations, Kind::Servers, talk()] {
        assert_eq!(next.current(ANA, &kind, Some(1)), None, "{kind:?}");
    }
}

#[test]
fn messages_are_not_readable_in_the_file() {
    let folder = Folder::new("sealed");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    assert_eq!(folder.private().exists(), ON_DISK);
    for file in std::fs::read_dir(&folder.0).unwrap().flatten() {
        let bytes = std::fs::read(file.path()).unwrap();
        for private in [SECRET, ANA, MARCO] {
            let mut parts = bytes.windows(private.len());
            assert!(
                !parts.any(|part| part == private.as_bytes()),
                "{:?}",
                file.path()
            );
        }
    }
}

#[test]
fn signing_out_leaves_nothing() {
    let folder = Folder::new("signed-out");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    assert!(launcher.account_is(""));
    assert!(!folder.private().exists());
    assert_eq!(messages(launcher, ANA), 0);
    // An answer that was still on its way is not kept.
    fill(launcher, ANA);
    assert!(!folder.private().exists());
    // The server list is everybody's.
    assert!(launcher.last("", &Kind::Servers).is_some());
    // Signed in again, it starts empty.
    launcher.account_is(ANA);
    assert_eq!(messages(launcher, ANA), 0);
}

#[test]
fn another_account_never_sees_it() {
    let folder = Folder::new("switched");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    // While the launcher runs.
    assert!(launcher.account_is(MARCO));
    assert!(!folder.private().exists());
    let seen = |launcher| (messages(launcher, ANA), messages(launcher, MARCO));
    assert_eq!(seen(launcher), (0, 0));
    fill(launcher, MARCO);
    assert_eq!(seen(launcher), (0, 1));
    // And between two starts: the file is Marco's.
    let next = folder.start();
    next.account_is(ANA);
    assert_eq!(seen(next), (0, 0));
    assert!(!folder.private().exists());
    // Signed out meanwhile in another program.
    fill(next, ANA);
    folder.start().account_is("");
    assert!(!folder.private().exists());
}

#[test]
fn a_broken_old_or_too_large_file_is_dropped() {
    let folder = Folder::new("broken");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    for file in [folder.public(), folder.private()] {
        if !file.exists() {
            continue;
        }
        let good = std::fs::read(&file).unwrap();
        let first_line = good.iter().position(|byte| *byte == b'\n').unwrap();
        // The version's digit is the last of the first line.
        let mut other_version = good.clone();
        other_version[first_line - 1] = b'0';
        let too_large = [good.clone(), vec![b' '; PUBLIC_MOST + 8192]].concat();
        let cut = good[..good.len() - 3].to_vec();
        for bad in [Vec::new(), cut, other_version, too_large] {
            std::fs::write(&file, &bad).unwrap();
            let next = folder.start();
            next.account_is(ANA);
            next.last(ANA, &Kind::Servers);
            assert!(!file.exists(), "{file:?}");
            // And it goes on from there.
            fill(next, ANA);
            assert!(file.exists());
        }
    }
}

#[test]
fn the_file_stays_within_its_size() {
    let folder = Folder::new("size");
    let launcher = folder.start();
    launcher.account_is(ANA);
    let long = "x".repeat(PRIVATE_MOST / 4);
    for number in 0..8 {
        let thread = json!({ "messages": [{ "id": "m", "text": long }] });
        let kind = Kind::Thread(number.to_string());
        launcher.keep(ANA, &kind, thread, None, launcher.changes());
    }
    written(launcher);
    if ON_DISK {
        let size = std::fs::metadata(folder.private()).unwrap().len();
        assert!(size > 0 && size < PRIVATE_MOST as u64 + 4096, "{size}");
    }
}

#[test]
fn a_live_event_while_no_page_is_open_is_there_at_the_next_look() {
    let folder = Folder::new("event");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    let event = json!({ "type": "message.new", "channel_id": "one", "message": message("m2") });
    launcher.happened(ANA, &event);
    // No request is needed for it.
    let list = launcher.current(ANA, &Kind::Conversations, Some(1));
    let list = list.unwrap();
    assert_eq!(list["unread"], 2);
    assert_eq!(list["conversations"][0]["last"]["id"], "m2");
    assert_eq!(messages(launcher, ANA), 2);
    launcher.read(ANA, "one");
    let list = launcher.last(ANA, &Kind::Conversations).unwrap();
    assert_eq!(list.value["unread"], 0);
    // Deleted in the portal: gone here and in the file.
    launcher.happened(
        ANA,
        &json!({ "type": "channel.deleted", "channel_id": "one" }),
    );
    written(launcher);
    let next = folder.start();
    next.account_is(ANA);
    assert_eq!((messages(launcher, ANA), messages(next, ANA)), (0, 0));
}

#[test]
fn a_deleted_message_goes_with_the_next_answer() {
    let folder = Folder::new("deleted");
    let launcher = folder.start();
    launcher.account_is(ANA);
    fill(launcher, ANA);
    let without = json!({ "id": "one", "messages": [] });
    launcher.keep(ANA, &talk(), without, Some(1), launcher.changes());
    written(launcher);
    let next = folder.start();
    next.account_is(ANA);
    assert_eq!((messages(launcher, ANA), messages(next, ANA)), (0, 0));
}

#[test]
fn an_answer_from_before_a_change_is_not_current() {
    let folder = Folder::new("changed");
    let launcher = folder.start();
    launcher.account_is(ANA);
    let current = || launcher.current(ANA, &Kind::Friends, None).is_some();
    let before = launcher.changes();
    launcher.outdate(ANA, &[Kind::Friends], false);
    launcher.keep(ANA, &Kind::Friends, json!({}), Some(0), before);
    assert!(!current());
    let now = launcher.changes();
    launcher.keep(ANA, &Kind::Friends, json!({}), Some(0), now);
    assert!(current());
    launcher.outdate(ANA, &[Kind::Friends], false);
    assert!(!current());
    assert!(launcher.last(ANA, &Kind::Friends).is_some());
}
