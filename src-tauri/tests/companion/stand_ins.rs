// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The two stand-ins: the game runtime with ROME VI in it, and the overlay's program.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Value};

/// The names this program has as each.
pub const GAME: &str = "runtime";
pub const OVERLAY: &str = "romevi-nui";
/// The folder of the whole test, and the launcher to start.
pub const ROOT: &str = "STANDIN_ROOT";
pub const LAUNCHER: &str = "STANDIN_LAUNCHER";
/// The runtime's own variables.
pub const MODS: &str = "STANDIN_MODS";
pub const MODS_ONLY: &str = "STANDIN_MODS_ONLY";
pub const SAVES: &str = "STANDIN_SAVES";
pub const SETTINGS_PLACE: &str = "title/settings.ini";
/// The folder of what the player answered on the game's first pages.
pub const ANSWERS: &str = "title/answers";
pub const VERSION: &str = "0.2.0";
/// Where each run of the game says what it is, and where the overlay takes its orders.
pub const RUNS: &str = "runs";
pub const ORDERS: &str = "orders";
/// How often the launcher called the overlay up.
pub const OPEN: &str = "open.json";
/// What the game on a server says of its connection, with its `switch`.
pub const SAYS: &str = "says.json";
/// A request the game makes once, and the answer to it.
pub const ASKS: &str = "asks.json";
pub const ASKED: &str = "asked.json";

const POLL: Duration = Duration::from_millis(200);
const ATTACH_TRIES: usize = 300;

fn root() -> PathBuf {
    PathBuf::from(std::env::var_os(ROOT).unwrap())
}

/// Written whole under another name first, so nobody reads half of it.
pub fn put(file: &Path, value: &Value) {
    let part = file.with_extension("part");
    std::fs::write(&part, value.to_string()).unwrap();
    std::fs::rename(part, file).unwrap();
}

/// What the test put into `file` for the game.
fn kept(file: &str) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(root().join(file)).ok()?).ok()
}

/// The runtime: loads its mods, then plays until it is closed.
pub fn game() {
    // As a mod reads it first, before ROME VI sets anything.
    let start = json!({
        "command_line": command_line(),
        "folder": std::env::current_dir().unwrap(),
        "environment": std::env::vars().collect::<BTreeMap<_, _>>(),
    });
    let beside = std::env::current_exe().unwrap();
    let own = beside.parent().unwrap().join("mods");
    let mut folders: Vec<PathBuf> = std::env::var_os(MODS)
        .map(PathBuf::from)
        .into_iter()
        .collect();
    if std::env::var_os(MODS_ONLY).is_none() {
        folders.push(own);
    }
    let mods: Vec<String> = folders
        .iter()
        .flat_map(|folder| std::fs::read_dir(folder).unwrap().flatten())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    let given = std::env::var("ROMEVI_LAUNCHER_PIPE").ok();
    let mut run = json!({
        "pid": std::process::id(),
        "arguments": std::env::args().skip(1).collect::<Vec<_>>(),
        "mods": mods,
        "saves": std::env::var(SAVES).ok(),
        "server": std::env::var("ROMEVI_SERVER").ok(),
        "asked_for_a_launcher": given.is_none(),
        "joined": null,
    });
    let (pipe, secret) = match given {
        Some(pipe) => (pipe, std::env::var("ROMEVI_LAUNCHER_SECRET").unwrap()),
        None => ask_for_a_launcher(&start, &folders),
    };
    let mut link = Link {
        pipe,
        secret,
        count: 0,
    };
    let others: Vec<&String> = mods.iter().filter(|name| *name != "romevi.dll").collect();
    link.ask(&json!({ "op": "self-check", "loaders": others, "vise": [] }));
    if let Some(server) = run["server"].as_str().map(str::to_owned) {
        let join = json!({ "op": "join", "address": server, "role": "guest",
                           "protocol": std::env::var("STANDIN_PROTOCOL").unwrap() });
        run["joined"] = link.ask(&join);
    }
    let runs = root().join(RUNS);
    let number = std::fs::read_dir(&runs).unwrap().count() + 1;
    put(&runs.join(format!("{number}.json")), &run);
    loop {
        let overlay =
            link.ask(&json!({ "op": "social", "start": true, "width": 1920, "height": 1080 }));
        if overlay["value"]["open"].is_u64() {
            put(&root().join(OPEN), &overlay["value"]["open"]);
        }
        let mut says = json!({ "op": "switch", "protocol": "41", "in_place": false, "why": "a stand-in",
                               "in_world": run["server"].is_string() });
        if run["server"].is_string() {
            if let Some(Value::Object(connection)) = kept(SAYS) {
                says.as_object_mut().unwrap().extend(connection);
            }
            if let Some(asks) = kept(ASKS) {
                std::fs::remove_file(root().join(ASKS)).unwrap();
                put(&root().join(ASKED), &link.ask(&asks));
            }
        }
        let answer = link.ask(&says);
        for order in [&answer["value"]["switch"], &answer["value"]["leave"]] {
            if let Some(id) = order["id"].as_u64() {
                assert_eq!(order["way"], "restart");
                link.ask(&json!({ "op": "switch-state", "id": id, "stage": "covered" }));
            }
        }
        std::thread::sleep(POLL);
    }
}

/// As ROME VI in the game does it: an open launcher, else one of its own beside the game.
fn ask_for_a_launcher(start: &Value, folders: &[PathBuf]) -> (String, String) {
    let pid = std::process::id().to_string();
    // It ends after this program does, so nobody waits for it.
    let beside = Command::new(std::env::var_os(LAUNCHER).unwrap())
        .args(["social", "--game", &pid])
        .spawn()
        .unwrap();
    drop(beside);
    let line = json!({
        "op": "attach", "v": 1, "version": VERSION,
        "runtime": { "name": "A runtime 1.0", "known": true },
        "switches": { "mods_folder": MODS, "only_folder": MODS_ONLY, "data_folder": SAVES },
        "mods_folders": folders,
        "settings": { "file": PathBuf::from(std::env::var_os(SAVES).unwrap()).join(SETTINGS_PLACE),
                      "place": SETTINGS_PLACE },
        "carry": [{ "file": PathBuf::from(std::env::var_os(SAVES).unwrap()).join(ANSWERS), "place": ANSWERS },
                  { "file": "C:/never/made", "place": "never" }],
        "start": start,
    });
    let pipe = format!(r"\\.\pipe\romevi-launcher-{}", user());
    for _ in 0..ATTACH_TRIES {
        if let Some(answer) = said(&pipe, &line.to_string()) {
            let answer: Value = serde_json::from_str(&answer).unwrap();
            let end = |name: &str| answer["value"][name].as_str().map(str::to_owned);
            return (
                end("pipe").unwrap_or_else(|| panic!("no link: {answer}")),
                end("secret").unwrap(),
            );
        }
        std::thread::sleep(POLL);
    }
    panic!("no launcher answered");
}

/// The Windows user's SID, as `whoami` gives it.
pub fn user() -> String {
    let output = Command::new("whoami")
        .args(["/user", "/fo", "csv", "/nh"])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    let sid = text.rsplit("\",\"").next().unwrap();
    sid.trim().trim_matches('"').to_owned()
}

fn command_line() -> String {
    // SAFETY: Windows' own text of this process, which stays.
    unsafe {
        let text = windows_sys::Win32::System::Environment::GetCommandLineW();
        let length = (0..).take_while(|&at| *text.add(at) != 0).count();
        String::from_utf16(std::slice::from_raw_parts(text, length)).unwrap()
    }
}

/// One line on a pipe and the one back; none while nobody has the pipe.
fn said(pipe: &str, line: &str) -> Option<String> {
    let mut stream = std::fs::File::options()
        .read(true)
        .write(true)
        .open(pipe)
        .ok()?;
    stream.write_all(format!("{line}\n").as_bytes()).ok()?;
    let mut answer = String::new();
    BufReader::new(stream).read_line(&mut answer).ok()?;
    answer.ends_with('\n').then(|| answer.trim_end().to_owned())
}

/// The game's end of its link.
struct Link {
    pipe: String,
    secret: String,
    count: u64,
}

impl Link {
    fn mac(&self, text: &str) -> String {
        let bytes = |at: usize| u8::from_str_radix(&self.secret[at..at + 2], 16).unwrap();
        let secret: Vec<u8> = (0..self.secret.len()).step_by(2).map(bytes).collect();
        let key = ring::hmac::Key::new(ring::hmac::HMAC_SHA256, &secret);
        let mac = ring::hmac::sign(&key, text.as_bytes());
        mac.as_ref()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect()
    }

    /// The launcher's answer; null when it is gone.
    fn ask(&mut self, request: &Value) -> Value {
        self.count += 1;
        let (count, nonce) = (self.count, format!("{:032x}", self.count));
        let payload = URL_SAFE_NO_PAD.encode(request.to_string());
        let proof = self.mac(&format!("request:{count}:{nonce}:{payload}"));
        let line = format!("REQUEST {count} {nonce} {proof} {payload}");
        let Some(answer) = said(&self.pipe, &line) else {
            return Value::Null;
        };
        let fields: Vec<&str> = answer.split(' ').collect();
        assert_eq!(
            fields[3],
            self.mac(&format!("response:{count}:{nonce}:{}", fields[2]))
        );
        serde_json::from_slice(&URL_SAFE_NO_PAD.decode(fields[2]).unwrap()).unwrap()
    }
}

/// The overlay's program: every order in the folder is a call to the launcher, its reply beside it.
pub fn overlay() {
    let say = |word: Value| {
        let mut output = std::io::stdout().lock();
        output.write_all(format!("{word}\n").as_bytes()).unwrap();
        output.flush().unwrap();
    };
    say(json!({ "t": "started", "picture": "p", "input": "i", "isolation": "a stand-in" }));
    let orders = root().join(ORDERS);
    let replies = orders.clone();
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            let Ok(word) = line.map(|line| serde_json::from_str::<Value>(&line).unwrap()) else {
                break;
            };
            if word["t"] == "reply" {
                put(&replies.join(format!("{}.reply", word["id"])), &word);
            } else if word["t"] == "quit" {
                break;
            }
        }
        std::process::exit(0);
    });
    loop {
        for entry in std::fs::read_dir(&orders).unwrap().flatten() {
            let file = entry.path();
            if file.extension().is_some_and(|ending| ending == "order") {
                let mut text = String::new();
                std::fs::File::open(&file)
                    .unwrap()
                    .read_to_string(&mut text)
                    .unwrap();
                std::fs::remove_file(&file).unwrap();
                say(serde_json::from_str(&text).unwrap());
            }
        }
        say(json!({ "t": "alive" }));
        std::thread::sleep(POLL);
    }
}
