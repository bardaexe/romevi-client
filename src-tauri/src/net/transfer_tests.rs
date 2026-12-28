// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A stand-in server that does what networks do: it stops sending, hangs up, answers slowly, lets a
//! link expire, is away and comes back.

use std::io::{BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};

use super::part::BLOCK;
use super::*;

/// Nothing here waits longer than it must: a stall is a connection that brings nothing at all.
const QUICK: Pace = Pace {
    stall: Duration::from_millis(400),
    open: Duration::from_millis(400),
    pauses: &[Duration::from_millis(1)],
};

/// What the server does with one connection.
#[derive(Clone, Copy)]
enum Does {
    Sends,
    /// Sends this many bytes, then nothing, with the connection open.
    Stops(usize),
    /// Sends this many bytes, then hangs up.
    Drops(usize),
    /// Never answers.
    Silent,
    /// Sends everything, whatever was asked.
    IgnoresRanges,
    Answers(u16),
    /// Sends other bytes than the file's.
    Lies,
    /// Sends small pieces with pauses, together longer than a stall.
    Slow,
}

struct Server {
    url: String,
    /// The byte each connection asked to begin at.
    asked: Arc<Mutex<Vec<u64>>>,
}

fn file() -> Vec<u8> {
    let length = BLOCK * 3 + BLOCK / 2;
    (0..length).map(|at| (at * 7 % 251) as u8).collect()
}

fn sha(bytes: &[u8]) -> String {
    let mut digest = Context::new(&SHA256);
    digest.update(bytes);
    hex(digest)
}

/// Serves [`file`], a connection each doing the next of `does`; the last one stays.
fn serve(does: &[Does]) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/file", listener.local_addr().unwrap());
    let asked = Arc::new(Mutex::new(Vec::new()));
    let (does, heard) = (does.to_vec(), asked.clone());
    std::thread::spawn(move || {
        for (at, stream) in listener.incoming().enumerate() {
            let does = does[at.min(does.len() - 1)];
            let heard = heard.clone();
            std::thread::spawn(move || answer(stream.unwrap(), does, &heard));
        }
    });
    Server { url, asked }
}

fn answer(mut stream: TcpStream, does: Does, asked: &Mutex<Vec<u64>>) -> Option<()> {
    let mut from = 0;
    for line in BufReader::new(stream.try_clone().ok()?).lines() {
        let line = line.ok()?.to_ascii_lowercase();
        if let Some(range) = line.strip_prefix("range: bytes=") {
            from = range.trim_end_matches('-').parse().ok()?;
        }
        if line.is_empty() {
            break;
        }
    }
    asked.lock().unwrap().push(from);
    let mut file = file();
    let whole = file.len();
    match does {
        Does::Silent => return hold(&stream),
        Does::Answers(status) => {
            let head = format!("HTTP/1.1 {status} No\r\ncontent-length: 0\r\n\r\n");
            return stream.write_all(head.as_bytes()).ok();
        }
        Does::IgnoresRanges => from = 0,
        Does::Lies => file.fill(0),
        _ => {}
    }
    let body = &file[from as usize..];
    let head = if from > 0 {
        format!(
            "206 Partial Content\r\ncontent-range: bytes {from}-{}/{whole}",
            whole - 1
        )
    } else {
        "200 OK".into()
    };
    let head = format!(
        "HTTP/1.1 {head}\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).ok()?;
    match does {
        Does::Stops(most) => {
            stream.write_all(&body[..most]).ok()?;
            hold(&stream)
        }
        Does::Drops(most) => stream.write_all(&body[..most]).ok(),
        Does::Slow => {
            for piece in body.chunks(body.len() / 10) {
                stream.write_all(piece).ok()?;
                std::thread::sleep(QUICK.stall / 5);
            }
            Some(())
        }
        _ => stream.write_all(body).ok(),
    }
}

/// Keeps the connection open until the other side ends it.
fn hold(mut stream: &TcpStream) -> Option<()> {
    let mut rest = [0];
    while stream.read(&mut rest).ok()? > 0 {}
    Some(())
}

fn plain(url: &str) -> Arc<dyn Source> {
    Arc::new(Plain {
        url: url.into(),
        agent: || crate::net::http::Http::split(5, 5).agent(),
        explain: |error| error.to_string(),
    })
}

fn temp(name: &str) -> PathBuf {
    let folder =
        std::env::temp_dir().join(format!("romevi-transfer-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

fn load(source: Arc<dyn Source>, to: &Path, hooks: &Hooks) -> Result<String, String> {
    let bytes = file();
    let sha256 = sha(&bytes);
    let wanted = Wanted {
        name: "file",
        size: Some(bytes.len() as u64),
        max: bytes.len() as u64,
        sha256: Some(&sha256),
    };
    fetch_at(&wanted, to, source, &|_, _| {}, hooks, QUICK)
}

/// Downloads from `server`, which must bring the file and leave nothing beside it.
fn arrives(name: &str, server: &Server) -> Vec<u64> {
    let folder = temp(name);
    let to = folder.join("file.zip");
    load(plain(&server.url), &to, &Hooks::default()).unwrap();
    assert!(std::fs::read(&to).unwrap() == file());
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);
    std::fs::remove_dir_all(folder).unwrap();
    server.asked.lock().unwrap().clone()
}

#[test]
fn a_connection_that_stops_or_breaks_is_gone_on_with_where_it_stopped() {
    let asked = arrives(
        "breaks",
        &serve(&[
            Does::Stops(BLOCK),
            Does::Silent,
            Does::Drops(BLOCK),
            Does::Answers(503),
            Does::Sends,
        ]),
    );
    // A hang-up may cost what was under way, never what had come before it.
    assert_eq!(asked[..3], [0, BLOCK as u64, BLOCK as u64]);
    assert!(asked[3] >= BLOCK as u64 && asked[3] <= 2 * BLOCK as u64);
    assert_eq!(asked[3], asked[4]);
    assert_eq!(asked.len(), 5);
}

#[test]
fn a_slow_connection_is_left_alone() {
    assert_eq!(arrives("slow", &serve(&[Does::Slow])), [0]);
}

#[test]
fn a_server_without_ranges_sends_it_all_again() {
    let asked = arrives(
        "no-ranges",
        &serve(&[Does::Stops(BLOCK), Does::IgnoresRanges]),
    );
    assert_eq!(asked, [0, BLOCK as u64]);
}

#[test]
fn a_file_that_is_another_is_loaded_once_more_and_then_refused() {
    assert_eq!(arrives("lied", &serve(&[Does::Lies, Does::Sends])), [0, 0]);
    let folder = temp("lies");
    let to = folder.join("file.zip");
    let server = serve(&[Does::Lies]);
    let error = load(plain(&server.url), &to, &Hooks::default()).unwrap_err();
    assert!(error.contains("SHA-256"), "{error}");
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 0);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_part_that_is_whole_already_is_used() {
    let folder = temp("whole");
    let to = folder.join("file.zip");
    // Whole blocks only, and a size nobody knows: the server is asked past the end.
    let bytes = file()[..BLOCK * 2].to_vec();
    let sha256 = sha(&bytes);
    let mut part = Part::open(&to, Some(&sha256)).unwrap();
    part.write(&bytes).unwrap();
    drop(part);
    let wanted = Wanted {
        name: "file",
        size: None,
        max: bytes.len() as u64,
        sha256: Some(&sha256),
    };
    let server = serve(&[Does::Answers(416)]);
    let hooks = Hooks::default();
    fetch_at(&wanted, &to, plain(&server.url), &|_, _| {}, &hooks, QUICK).unwrap();
    assert!(std::fs::read(&to).unwrap() == bytes);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Links that work once, as one that expired.
struct Links {
    server: Server,
    given: AtomicUsize,
}

impl Source for Links {
    fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
        self.given.fetch_add(1, Ordering::SeqCst);
        let agent = crate::net::http::Http::split(5, 5).agent();
        source::get(&agent, &self.server.url, from)
            .map_err(|error| source::miss_of(error, |error| error.to_string()))
    }
}

#[test]
fn an_expired_link_is_asked_for_anew_and_a_refusal_that_stays_ends_it() {
    let folder = temp("links");
    let to = folder.join("file.zip");
    let links = Arc::new(Links {
        server: serve(&[Does::Drops(BLOCK), Does::Answers(403), Does::Sends]),
        given: AtomicUsize::new(0),
    });
    load(links.clone(), &to, &Hooks::default()).unwrap();
    assert_eq!(links.given.load(Ordering::SeqCst), 3);

    std::fs::remove_file(&to).unwrap();
    let links = Arc::new(Links {
        server: serve(&[Does::Answers(403)]),
        given: AtomicUsize::new(0),
    });
    let error = load(links.clone(), &to, &Hooks::default()).unwrap_err();
    assert!(error.contains("403"), "{error}");
    assert_eq!(links.given.load(Ordering::SeqCst), REFUSALS);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Stops the download once `BLOCK * 2` bytes and a bit are there, as a launcher that is closed.
fn stop_halfway(to: &Path) {
    let server = serve(&[Does::Stops(BLOCK * 2 + 100)]);
    let bytes = file();
    let sha256 = sha(&bytes);
    let wanted = Wanted {
        name: "file",
        size: Some(bytes.len() as u64),
        max: bytes.len() as u64,
        sha256: Some(&sha256),
    };
    let enough = Arc::new(AtomicBool::new(false));
    let hooks = Hooks {
        stopped: Box::new({
            let enough = enough.clone();
            move || enough.load(Ordering::SeqCst)
        }),
        patience: None,
        ..Hooks::default()
    };
    let got = |got: u64, _| {
        if got > 2 * BLOCK as u64 {
            enough.store(true, Ordering::SeqCst);
        }
    };
    let result = fetch_at(&wanted, to, plain(&server.url), &got, &hooks, QUICK);
    assert_eq!(result.unwrap_err(), STOPPED);
}

fn part_in(folder: &Path) -> PathBuf {
    let mut parts = (std::fs::read_dir(folder).unwrap())
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "part"));
    parts.next().unwrap()
}

#[test]
fn what_came_is_kept_over_a_restart_but_for_what_is_damaged() {
    let folder = temp("restart");
    let to = folder.join("file.zip");
    stop_halfway(&to);
    assert!(!to.exists());
    let server = serve(&[Does::Sends]);
    load(plain(&server.url), &to, &Hooks::default()).unwrap();
    assert_eq!(*server.asked.lock().unwrap(), [2 * BLOCK as u64]);

    std::fs::remove_file(&to).unwrap();
    stop_halfway(&to);
    let part = part_in(&folder);
    let mut bytes = std::fs::read(&part).unwrap();
    bytes[BLOCK + 5] ^= 1;
    std::fs::write(&part, bytes).unwrap();
    let server = serve(&[Does::Sends]);
    load(plain(&server.url), &to, &Hooks::default()).unwrap();
    assert_eq!(*server.asked.lock().unwrap(), [BLOCK as u64]);
    assert!(std::fs::read(&to).unwrap() == file());
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn another_version_never_goes_on_with_this_one_s_part() {
    let folder = temp("versions");
    let to = folder.join("file.zip");
    stop_halfway(&to);
    let old = part_in(&folder);
    let part = Part::open(&to, Some(&sha(b"another"))).unwrap();
    assert_eq!(part.len(), 0);
    assert!(!old.exists());
    drop(part);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn two_downloads_of_one_file_load_it_once() {
    let folder = temp("two");
    let to = folder.join("file.zip");
    let server = serve(&[Does::Slow]);
    std::thread::scope(|scope| {
        for _ in 0..2 {
            scope.spawn(|| load(plain(&server.url), &to, &Hooks::default()).unwrap());
        }
    });
    assert_eq!(server.asked.lock().unwrap().len(), 1);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_network_that_is_away_is_said_and_waited_for() {
    let folder = temp("away");
    let to = folder.join("file.zip");
    // Nobody listens there until the download has said that it waits.
    let taken = TcpListener::bind("127.0.0.1:0").unwrap();
    let server = Arc::new(Mutex::new(format!(
        "http://{}/",
        taken.local_addr().unwrap()
    )));
    drop(taken);
    struct Moves(Arc<Mutex<String>>);
    impl Source for Moves {
        fn open(&self, from: u64) -> Result<ureq::Response, Miss> {
            let url = self.0.lock().unwrap().clone();
            let agent = crate::net::http::Http::split(5, 5).agent();
            source::get(&agent, &url, from)
                .map_err(|error| source::miss_of(error, |error| error.to_string()))
        }
    }
    let said = Arc::new(Mutex::new(Vec::new()));
    let hooks = Hooks {
        waits: Box::new({
            let (said, server) = (said.clone(), server.clone());
            move |why| {
                let mut said = said.lock().unwrap();
                if why.is_some() && said.is_empty() {
                    *server.lock().unwrap() = serve(&[Does::Sends]).url;
                }
                if said.last() != Some(&why.is_some()) {
                    said.push(why.is_some());
                }
            }
        }),
        patience: None,
        ..Hooks::default()
    };
    load(Arc::new(Moves(server)), &to, &hooks).unwrap();
    assert_eq!(*said.lock().unwrap(), [true, false]);
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn stop_works_while_nothing_answers_and_patience_ends_by_itself() {
    let folder = temp("stop");
    let to = folder.join("file.zip");
    let server = serve(&[Does::Silent]);
    let looks = AtomicUsize::new(0);
    let hooks = Hooks {
        stopped: Box::new(move || looks.fetch_add(1, Ordering::SeqCst) > 2),
        patience: None,
        ..Hooks::default()
    };
    assert_eq!(load(plain(&server.url), &to, &hooks).unwrap_err(), STOPPED);
    let hooks = Hooks {
        patience: Some(Duration::ZERO),
        ..Hooks::default()
    };
    assert_eq!(
        load(plain(&server.url), &to, &hooks).unwrap_err(),
        no_connection()
    );
    // The turn is free again.
    load(plain(&serve(&[Does::Sends]).url), &to, &Hooks::default()).unwrap();
    std::fs::remove_dir_all(folder).unwrap();
}
