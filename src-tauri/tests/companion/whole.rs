// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The test itself: it sets everything up, presses the buttons and looks at each run of the game.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};

use super::stand_ins::*;

/// The key of this test's package. It signs nothing else.
const KEY_SEED: [u8; 32] = [7; 32];
/// Bytes of a key's digest that name it.
const KEY_ID_BYTES: usize = 8;
const SERVER: &str = "127.0.0.1:46060";
/// The protocol of the server, and how the launcher's own tests are asked to be it.
const PROTOCOL: &str = "17";
const SERVER_TEST: &str = "online::join::tests::a_server_for_the_companions_test";
/// The launcher's folder of settings in the user's application data.
const SETTINGS_FOLDER: &str = "romevi";
/// How long each step may take on a busy PC.
const STEP: Duration = Duration::from_secs(90);
/// How long an answer is waited for that may not come.
const REFUSAL_WAIT: Duration = Duration::from_secs(1);
const POLL: Duration = Duration::from_millis(100);
const ARGUMENTS: [&str; 3] = ["run", r"C:\the game\game.exe", "-x"];

/// A program this test started, ended with it.
struct Ours(Child);

impl Drop for Ours {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait<Found>(what: &str, look: impl Fn() -> Option<Found>) -> Found {
    let began = Instant::now();
    loop {
        if let Some(found) = look() {
            return found;
        }
        assert!(began.elapsed() < STEP, "{what} did not happen");
        std::thread::sleep(POLL);
    }
}

fn read(file: &Path) -> Option<Value> {
    serde_json::from_slice(&std::fs::read(file).ok()?).ok()
}

struct Whole {
    root: PathBuf,
    calls: std::cell::Cell<u64>,
}

/// Whatever happened, no run of the game stays; the launcher beside it ends after it.
impl Drop for Whole {
    fn drop(&mut self) {
        for entry in std::fs::read_dir(self.root.join(RUNS))
            .into_iter()
            .flatten()
            .flatten()
        {
            if let Some(run) = read(&entry.path()) {
                let pid = run["pid"].to_string();
                let _ = Command::new("taskkill").args(["/F", "/PID", &pid]).output();
            }
        }
    }
}

impl Whole {
    /// The nth run of the game, once it said what it is.
    fn game(&self, number: usize) -> Value {
        let file = self.root.join(RUNS).join(format!("{number}.json"));
        let run = wait(&format!("run {number} of the game"), || read(&file));
        println!("run {number}: {run}");
        run
    }

    /// A call of the overlay's page and its answer.
    fn call(&self, name: &str, args: Value) -> Value {
        let id = self.calls.get() + 1;
        self.calls.set(id);
        let orders = self.root.join(ORDERS);
        let call = json!({ "t": "call", "id": id, "name": name, "args": args });
        put(&orders.join(format!("{id}.order")), &call);
        let reply = orders.join(format!("{id}.reply"));
        let reply = wait(&format!("the answer to {name}"), || read(&reply));
        assert_eq!(reply["ok"], true, "{name}: {reply}");
        reply["body"].clone()
    }

    /// Why the launcher refused the last join; null for none, or while no overlay runs.
    fn refusal(&self) -> Value {
        let id = self.calls.get() + 1;
        self.calls.set(id);
        let orders = self.root.join(ORDERS);
        put(
            &orders.join(format!("{id}.order")),
            &json!({ "t": "call", "id": id, "name": "snapshot", "args": {} }),
        );
        std::thread::sleep(REFUSAL_WAIT);
        let reply = read(&orders.join(format!("{id}.reply"))).unwrap_or_default();
        reply["body"]["play"]["switch_error"].clone()
    }

    fn act(&self, area: &str, kind: &str) -> Value {
        let answer = self.call("act", json!({ "action": { "area": area, "type": kind } }));
        println!("{kind}: {answer}");
        answer
    }
}

/// A sign-in of nobody, in the settings' folder this run has for itself.
fn sign_in(roaming: &Path) {
    let folder = roaming.join(SETTINGS_FOLDER);
    std::fs::create_dir_all(&folder).unwrap();
    let account = json!({ "access_token": "a", "refresh_token": "r", "expires_at": u32::MAX,
        "account": { "id": "0193b7d2-aaaa-7000-8000-000000000001", "username": "nobody",
                     "nickname": "Nobody", "roles": [], "trusted": false } });
    std::fs::write(folder.join("account.json"), account.to_string()).unwrap();
}

/// A portal that knows one thing: the ticket the server takes. Its address.
fn portal() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || answer(stream));
        }
    });
    address
}

fn answer(mut stream: TcpStream) {
    let mut reader = BufReader::new(stream.try_clone().unwrap());
    let (mut first, mut length) = (String::new(), 0);
    let _ = reader.read_line(&mut first);
    loop {
        let mut line = String::new();
        if reader.read_line(&mut line).unwrap_or(0) <= 2 {
            break;
        }
        if let Some(value) = line.to_ascii_lowercase().strip_prefix("content-length:") {
            length = value.trim().parse().unwrap_or(0);
        }
    }
    let _ = reader.take(length).read_to_end(&mut Vec::new());
    let join = first.starts_with("POST /api/v1/launcher/join ");
    let (status, body) = if join {
        (
            "200 OK",
            json!({ "ticket": "portal-ticket", "expires_in": 60 }).to_string(),
        )
    } else {
        ("404 Not Found", "{}".into())
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

/// ROME VI's home with one version, signed.
fn install(root: &Path, this: &Path) {
    let version = root.join("home").join("versions").join(VERSION);
    let nui = version.join("framework").join("nui");
    std::fs::create_dir_all(&nui).unwrap();
    std::fs::copy(this, nui.join(format!("{OVERLAY}.exe"))).unwrap();
    std::fs::write(
        version.join("framework").join("romevi-client.dll"),
        format!("ROMEVI-SESSION-PROTOCOL={PROTOCOL};"),
    )
    .unwrap();
    let digest = ring::digest::digest(&ring::digest::SHA256, &std::fs::read(this).unwrap());
    let manifest = json!({ "format": 1, "product": "mod", "channel": "local", "platform": "windows",
        "version": VERSION,
        "files": [{ "path": format!("framework/nui/{OVERLAY}.exe"), "sha256": hex(digest.as_ref()) }] });
    let key = Ed25519KeyPair::from_seed_unchecked(&KEY_SEED).unwrap();
    let id = ring::digest::digest(&ring::digest::SHA256, key.public_key().as_ref());
    let header = json!({ "alg": "EdDSA", "typ": "romevi-release-manifest+jws",
                         "kid": hex(&id.as_ref()[..KEY_ID_BYTES]) });
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let input = format!("{}.{}", part(&header), part(&manifest));
    let signature = URL_SAFE_NO_PAD.encode(key.sign(input.as_bytes()));
    std::fs::write(version.join("manifest.jws"), format!("{input}.{signature}")).unwrap();
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn names(value: &Value) -> Vec<&str> {
    let mut names: Vec<&str> = value
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    names.sort_unstable();
    names
}

/// Why it is passed over here, or the server's program.
fn server_to_use() -> Result<PathBuf, String> {
    let server =
        std::env::var_os("ROMEVI_TEST_SERVER").ok_or("ROMEVI_TEST_SERVER names no server")?;
    let key = Ed25519KeyPair::from_seed_unchecked(&KEY_SEED).unwrap();
    let public = URL_SAFE_NO_PAD.encode(key.public_key().as_ref());
    if option_env!("ROMEVI_MOD_KEY") != Some(public.as_str()) {
        return Err(format!(
            "the launcher was built without ROMEVI_MOD_KEY={public}"
        ));
    }
    if std::fs::exists(format!(r"\\.\pipe\romevi-launcher-{}", user())).unwrap_or(true) {
        return Err("a ROME VI launcher is open on this PC".into());
    }
    UdpSocket::bind(SERVER).map_err(|_| format!("something already uses {SERVER}"))?;
    Ok(server.into())
}

pub fn run(this: &Path) {
    let server = match server_to_use() {
        Ok(server) => server,
        Err(why) => return println!("the launcher beside another's game: passed over, {why}"),
    };
    let root = std::env::temp_dir().join(format!("romevi-companion-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let at = |path: &str| root.join(path);
    for folder in [
        "runtime/mods",
        "player/title",
        RUNS,
        ORDERS,
        "roaming",
        "local",
    ] {
        std::fs::create_dir_all(at(folder)).unwrap();
    }
    let program = at("runtime").join(format!("{GAME}.exe"));
    std::fs::copy(this, &program).unwrap();
    std::fs::write(at("runtime/mods/romevi.dll"), "ours").unwrap();
    std::fs::write(at("runtime/mods/fps.dll"), "theirs").unwrap();
    std::fs::write(at("player/title/settings.ini"), "fps = 60").unwrap();
    std::fs::write(at("player/title/story"), "the player's").unwrap();
    install(&root, this);
    sign_in(&at("roaming"));
    let portal = portal();
    let _server = Ours(
        Command::new(server)
            .args([SERVER_TEST, "--exact", "--ignored"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    wait("the server", || {
        UdpSocket::bind(SERVER).is_err().then_some(())
    });

    let first = Command::new(&program)
        .args(ARGUMENTS)
        .current_dir(at("runtime"))
        .env(ROOT, &root)
        .env(LAUNCHER, env!("CARGO_BIN_EXE_romevi"))
        .env(SAVES, at("player"))
        .env("STANDIN_PROTOCOL", PROTOCOL)
        .env("ROMEVI_PORTAL_URL", &portal)
        .env("ROMEVI_MOD_HOME", at("home"))
        .env("APPDATA", at("roaming"))
        .env("LOCALAPPDATA", at("local"))
        .spawn()
        .unwrap();
    let _first = Ours(first);
    let whole = Whole {
        root: root.clone(),
        calls: Default::default(),
    };

    // Single player, as the player's launcher started it.
    let single = whole.game(1);
    assert_eq!(names(&single["mods"]), ["fps.dll", "romevi.dll"]);
    assert_eq!(single["asked_for_a_launcher"], true);
    whole.act("settings", "accept_telemetry_notice");
    let shown = whole.call("snapshot", json!({}));
    assert_eq!(shown["play"]["attached"]["runtime"], "A runtime 1.0");
    assert_eq!(
        names(&shown["play"]["attached"]["found"]["loaders"]),
        ["fps.dll"]
    );

    // Not with the other mod; without it once the player agreed.
    let asked = whole.act("play", "join_local");
    assert_eq!(asked["next"], "other_mods");
    assert_eq!(names(&asked["mods"]), ["fps.dll"]);
    whole.act("play", "hold_mods_back");
    assert_eq!(whole.act("play", "join_local")["next"], "switching");
    let there = root.join(RUNS).join("2.json");
    wait("the start on the server", || {
        if there.is_file() {
            return Some(());
        }
        // Between two runs of the game nobody answers for the overlay, so this looks only at first.
        let refused = whole.refusal();
        assert!(refused.is_null(), "{refused}");
        None
    });
    let online = whole.game(2);
    assert_eq!(names(&online["mods"]), ["romevi.dll"]);
    assert_eq!(online["server"], SERVER);
    assert_eq!(online["arguments"], single["arguments"]);
    assert_eq!(online["asked_for_a_launcher"], false);
    assert_eq!(online["joined"]["ok"], true, "{online}");
    let saves = PathBuf::from(online["saves"].as_str().unwrap());
    assert!(saves.starts_with(at("home")));
    assert_eq!(
        std::fs::read_to_string(saves.join(SETTINGS_PLACE)).unwrap(),
        "fps = 60"
    );
    assert!(!saves.join("title/story").exists());
    assert_eq!(whole.call("snapshot", json!({}))["play"]["address"], SERVER);

    // Back to single player with every mod.
    assert_eq!(whole.act("play", "leave_server")["next"], "leaving");
    let again = whole.game(3);
    for same in ["mods", "saves", "server", "arguments"] {
        assert_eq!(again[same], single[same], "{same}");
    }
    assert_eq!(whole.call("snapshot", json!({}))["play"]["address"], "");

    // The game closes, and the launcher beside it ends.
    let pid = again["pid"].to_string();
    Command::new("taskkill")
        .args(["/F", "/PID", &pid])
        .output()
        .unwrap();
    let pipe = format!(r"\\.\pipe\romevi-launcher-{}", user());
    wait("the launcher's end", || {
        (!std::fs::exists(&pipe).unwrap_or(true)).then_some(())
    });

    let holds = |path: &str| std::fs::read_to_string(at(path)).unwrap();
    assert_eq!(holds("runtime/mods/fps.dll"), "theirs");
    assert_eq!(holds("runtime/mods/romevi.dll"), "ours");
    assert_eq!(holds("player/title/story"), "the player's");
    assert_eq!(std::fs::read_dir(at("runtime/mods")).unwrap().count(), 2);
    drop(_server);
    let _ = std::fs::remove_dir_all(&root);
    println!("the launcher beside another's game: ok");
}
