// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The calls of the pages against a portal on this PC that counts what it is asked. The launcher is
//! this very test again, in a process with a settings folder and a portal of its own: once with
//! the portal there, then started again without it.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use super::here;
use crate::online::social::{call, Call};
use crate::online::{account, live, servers};

const ME: &str = "0193b7d2-aaaa-7000-8000-000000000001";
const TALK: &str = "0193b7d2-bbbb-7000-8000-000000000001";
/// What the started process is to do ([`the_launcher`]).
const PART: &str = "ROMEVI_TEST_REMEMBERED";
/// Its folder.
const HOME: &str = "ROMEVI_TEST_HOME";
/// The longest wait for something that is on its way.
const MOST: Duration = Duration::from_secs(30);

/// What the portal was asked, by path, and whether its events may go on.
#[derive(Default)]
struct Portal {
    asked: Mutex<BTreeMap<String, u32>>,
    said: Mutex<bool>,
    may_say: Condvar,
}

fn line(id: &str) -> Value {
    json!({ "id": id, "text": id, "created_at": id,
            "user": { "id": "ana", "name": "Ana", "image": "/a/1" } })
}

impl Portal {
    fn start(self: &Arc<Self>) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}", listener.local_addr().unwrap());
        let (portal, own) = (self.clone(), address.clone());
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let (portal, own) = (portal.clone(), own.clone());
                std::thread::spawn(move || portal.answer(stream, &own));
            }
        });
        address
    }

    fn answer(&self, mut stream: TcpStream, own: &str) {
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut first = String::new();
        let _ = reader.read_line(&mut first);
        let mut header = String::new();
        while reader.read_line(&mut header).unwrap_or(0) > 2 {
            header.clear();
        }
        let path = first.split(' ').nth(1).unwrap_or_default();
        let path = path.split('?').next().unwrap_or_default();
        let name = path.trim_start_matches("/api/v1/").to_owned();
        *self.asked.lock().unwrap().entry(name.clone()).or_default() += 1;
        if name == "say" {
            *self.said.lock().unwrap() = true;
            self.may_say.notify_all();
        }
        if name == "launcher/events" {
            return self.events(stream);
        }
        let body = match name.as_str() {
            "asked" => json!(*self.asked.lock().unwrap()),
            "launcher/friends" => {
                json!({ "friends": [], "incoming": [], "outgoing": [], "blocked": [] })
            }
            "launcher/chat/conversations" => json!({ "unread": 1,
                "events_url": format!("{own}/api/v1/launcher/events"),
                "conversations": [{ "id": TALK, "last": line("m1"), "at": "m1", "unread": 1 }] }),
            "public/servers" => json!({ "total": 0, "servers": [] }),
            _ => json!({ "id": TALK, "can_send": true, "messages": [line("m1")] }),
        };
        let body = body.to_string();
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
            body.len()
        );
    }

    /// The open answer: its place at once, a message once it may be said.
    fn events(&self, mut stream: TcpStream) {
        let first = json!({ "after": "r.1", "events": [], "missed": false });
        let _ = write!(
            stream,
            "HTTP/1.1 200 OK\r\nConnection: close\r\n\r\ndata: {first}\n\n"
        );
        let said = self.said.lock().unwrap();
        drop(self.may_say.wait_while(said, |said| !*said).unwrap());
        let event = json!({ "type": "message.new", "channel_id": TALK, "message": line("m2") });
        let news = json!({ "after": "r.2", "events": [event], "missed": false });
        let _ = write!(stream, "data: {news}\n\n");
        // It stays open.
        std::thread::sleep(MOST);
    }
}

/// Runs this test again as a launcher that does `part` in `home`.
fn launcher(part: &str, home: &Path, portal: &str) {
    let done = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "--ignored", "--nocapture"])
        .arg(
            concat!(module_path!(), "::the_launcher")
                .split_once("::")
                .unwrap()
                .1,
        )
        .env(PART, part)
        .env(HOME, home)
        .env("APPDATA", home)
        .env("XDG_DATA_HOME", home)
        .env("HOME", home)
        .env("ROMEVI_PORTAL_URL", portal)
        .output()
        .unwrap();
    let said = String::from_utf8_lossy(&done.stdout).into_owned();
    let errors = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{part}: {said}{errors}");
    assert!(said.contains("1 passed"), "{part}: {said}");
}

#[test]
fn one_request_of_a_kind_live_events_and_a_start_offline() {
    let home = std::env::temp_dir().join(format!("romevi-whole-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let folder = home.join(crate::core::brand::FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let signed_in = json!({ "access_token": "token-of-a-test", "refresh_token": "r",
        "expires_at": u32::MAX,
        "account": { "id": ME, "username": "me", "nickname": "Me", "roles": [], "trusted": true } });
    std::fs::write(folder.join("account.json"), signed_in.to_string()).unwrap();
    let address = Arc::new(Portal::default()).start();
    launcher("online", &home, &address);
    // Nobody listens there: port 1 of this PC.
    launcher("offline", &home, "http://127.0.0.1:1");
    std::fs::remove_dir_all(&home).unwrap();
}

/// The launcher in a process of its own ([`launcher`]).
#[test]
#[ignore = "started by one_request_of_a_kind_live_events_and_a_start_offline"]
fn the_launcher() {
    match std::env::var(PART).as_deref() {
        Ok("online") => online(),
        Ok("offline") => offline(),
        _ => {}
    }
}

fn asked(what: &str) -> u64 {
    let url = format!("{}/api/v1/asked", crate::core::brand::portal_url());
    let asked: Value = ureq::get(&url).call().unwrap().into_json().unwrap();
    asked[what].as_u64().unwrap_or(0)
}

/// Waits for something on its way on another thread.
fn until(what: &str, is: impl Fn() -> bool) {
    let started = Instant::now();
    while !is() {
        assert!(started.elapsed() < MOST, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn unread() -> Value {
    call(&Call::Conversations).unwrap()["unread"].clone()
}

fn online() {
    const LIST: &str = "launcher/chat/conversations";
    let thread = || Call::Thread {
        id: TALK.into(),
        before: None,
    };
    let start = super::start();
    assert_eq!(start.account.unwrap().id, ME);
    assert!(start.friends.is_none() && start.conversations.is_none());
    // The window and the overlay at once.
    let both: Vec<_> = (0..2)
        .map(|_| std::thread::spawn(|| call(&Call::Friends).unwrap()))
        .collect();
    both.into_iter().for_each(|page| drop(page.join().unwrap()));
    assert_eq!(asked("launcher/friends"), 1);
    servers::list().unwrap();
    servers::list().unwrap();
    assert_eq!(asked("public/servers"), 1);
    // Somebody listens; from then on the list needs no request.
    let place = call(&Call::News { after: None }).unwrap()["after"].clone();
    until("the events", || live::steady().is_some());
    unread();
    let read = asked(LIST);
    let list = call(&Call::Conversations).unwrap();
    assert_eq!((asked(LIST), &list["unread"]), (read, &json!(1)));
    assert!(list.get("events_url").is_none());
    // A conversation and its messages are one request.
    call(&Call::Conversation { id: TALK.into() }).unwrap();
    call(&thread()).unwrap();
    assert_eq!(asked(&format!("{LIST}/{TALK}")), 1);
    // A message while no page is open.
    let url = format!("{}/api/v1/say", crate::core::brand::portal_url());
    ureq::get(&url).call().unwrap();
    until("the message", || unread() == 2);
    let thread = call(&thread()).unwrap();
    assert_eq!(thread["messages"][1]["id"], "m2");
    let portal = crate::core::brand::portal_url();
    let picture = &thread["messages"][1]["user"]["image"];
    assert_eq!(picture, &json!(format!("{portal}/a/1")));
    assert_eq!((asked(LIST), asked(&format!("{LIST}/{TALK}"))), (read, 1));
    let news = call(&Call::News {
        after: place.as_str().map(str::to_owned),
    });
    assert_eq!(news.unwrap()["who"], ME);
    here().write();
}

fn offline() {
    let start = super::start();
    assert_eq!(start.account.unwrap().id, ME);
    assert!(start.servers.is_some());
    assert_eq!(start.friends.is_some(), cfg!(windows));
    let last = Call::LastThread { id: TALK.into() };
    if cfg!(windows) {
        assert_eq!(start.conversations.unwrap().value["unread"], 2);
        let messages = call(&last).unwrap()["value"]["messages"].clone();
        assert_eq!(messages.as_array().unwrap().len(), 2);
    }
    assert_eq!(call(&Call::Friends).unwrap_err().status, 0);
    assert!(servers::list().is_err());
    let folder = account::folder().join(super::FOLDER);
    for file in std::fs::read_dir(&folder).unwrap().flatten() {
        let bytes = std::fs::read(file.path()).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("token-of-a-test") && !text.contains(TALK));
    }
    account::sign_out();
    assert!(!folder.join(super::PRIVATE_FILE).exists());
    assert!(super::start().friends.is_none());
    assert_eq!(call(&last).unwrap_err().status, 401);
}
