// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The test itself: it sets everything up, presses the buttons and looks at each run of the game.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream, UdpSocket};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::{Ed25519KeyPair, KeyPair};
use serde_json::{json, Value};

use super::discord::Discord;
use super::stand_ins::*;

/// The key of this test's package. It signs nothing else.
const KEY_SEED: [u8; 32] = [7; 32];
/// Bytes of a key's digest that name it.
const KEY_ID_BYTES: usize = 8;
/// The version the portal has, and its package's name.
const NEWER: &str = "0.3.0";
const PACKAGE: &str = "romevi-mod-windows.zip";
/// A listed server the portal names, which is the same one.
const LISTED: &str = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
const LISTED_NAME: &str = "Vice Nights";
/// ROME VI's first DLL, of the version the player has in the mods folder and of the newer one.
const OLD_FIRST: &str = "ours";
const NEW_FIRST: &str = "ours, newer";
/// Why the game lost its server, in its words.
const LOST: &str = "The connection to the server was lost.";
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

/// The server, once it answers. Its end is a server that was killed.
fn start_server(program: &Path) -> Ours {
    let server = Ours(
        Command::new(program)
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
    server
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

    /// What the overlay shows now; null while none runs.
    fn shown(&self) -> Value {
        let id = self.calls.get() + 1;
        self.calls.set(id);
        let orders = self.root.join(ORDERS);
        put(
            &orders.join(format!("{id}.order")),
            &json!({ "t": "call", "id": id, "name": "snapshot", "args": {} }),
        );
        std::thread::sleep(REFUSAL_WAIT);
        let reply = read(&orders.join(format!("{id}.reply"))).unwrap_or_default();
        reply["body"].clone()
    }

    /// The nth run of the game, started into a server the player joined: they agree to what the
    /// launcher asks before it, and allow the server nothing.
    fn joined(&self, number: usize) -> Value {
        let there = self.root.join(RUNS).join(format!("{number}.json"));
        let answered = std::cell::Cell::new(false);
        wait(&format!("run {number}, on the server"), || {
            if there.is_file() {
                return Some(());
            }
            // Between two runs of the game nobody answers for the overlay, so this looks only at first.
            let shown = self.shown();
            let refused = &shown["play"]["switch_error"];
            assert!(refused.is_null(), "{refused}");
            let asked = &shown["job"]["join_prompt"];
            if !answered.get() && asked.is_object() {
                println!("asked before the join: {asked}");
                let agree = json!({ "area": "play", "type": "join_answer", "id": asked["id"],
                                    "cancel": false, "wishes": [] });
                self.call("act", json!({ "action": agree }));
                answered.set(true);
            }
            None
        });
        assert!(
            answered.get(),
            "the player was asked what the server may do"
        );
        self.game(number)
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

/// What the portal has of ROME VI for other launchers.
struct Release {
    listed: Value,
    manifest: String,
    package: Vec<u8>,
}

/// A portal that knows the ticket the server takes, and one release. Its address.
fn portal(release: Release) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let release = Arc::new(release);
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let release = release.clone();
            std::thread::spawn(move || answer(stream, &release));
        }
    });
    address
}

fn answer(mut stream: TcpStream, release: &Release) {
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
    let said = |value: Value| ("200 OK", value.to_string().into_bytes());
    let (status, body) = match first.rsplit_once(' ').map_or("", |(asked, _)| asked) {
        "POST /api/v1/launcher/join" => {
            said(json!({ "ticket": "portal-ticket", "expires_in": 60 }))
        }
        page if page == format!("GET /api/v1/public/servers/{LISTED}/page") => said(json!({
            "id": LISTED, "name": LISTED_NAME, "owner": "o", "players": 2, "max_players": 8,
            "address": "127.0.0.1", "port": 46060, "icon_url": null })),
        "GET /api/v1/downloads" => said(release.listed.clone()),
        "GET /api/v1/downloads/m" => said(json!({ "url": "/api/v1/downloads/m/file" })),
        "GET /api/v1/downloads/m/manifest" => said(json!({ "manifest": release.manifest })),
        "GET /api/v1/downloads/m/file" => ("200 OK", release.package.clone()),
        _ => ("404 Not Found", b"{}".to_vec()),
    };
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    let _ = stream.write_all(&body);
}

/// The files of a version of ROME VI, by path.
fn files_of(this: &Path, version: &str) -> Vec<(String, Vec<u8>)> {
    let mark = format!("ROMEVI-SESSION-PROTOCOL={PROTOCOL}; of {version}");
    vec![
        ("framework/romevi-client.dll".into(), mark.into_bytes()),
        ("framework/romevi-lua.dll".into(), b"scripts".to_vec()),
        (
            format!("framework/nui/{OVERLAY}.exe"),
            std::fs::read(this).unwrap(),
        ),
        ("mods/romevi.dll".into(), NEW_FIRST.into()),
        (
            "mods/known.sha256".into(),
            format!(
                "{}\n{}\n",
                sha256(OLD_FIRST.as_bytes()),
                sha256(NEW_FIRST.as_bytes())
            )
            .into(),
        ),
    ]
}

/// The signed manifest of a version, in the package `package`.
fn manifest(files: &[(String, Vec<u8>)], version: &str, package: &[u8]) -> String {
    let files: Vec<Value> = files
        .iter()
        .map(|(path, bytes)| json!({ "path": path, "sha256": sha256(bytes) }))
        .collect();
    let payload = json!({ "format": 1, "product": "mod", "channel": "release", "platform": "windows",
        "version": version, "files": files,
        "package": { "name": PACKAGE, "size": package.len(), "sha256": sha256(package) } });
    let key = Ed25519KeyPair::from_seed_unchecked(&KEY_SEED).unwrap();
    let id = ring::digest::digest(&ring::digest::SHA256, key.public_key().as_ref());
    let header = json!({ "alg": "EdDSA", "typ": "romevi-release-manifest+jws",
                         "kid": hex(&id.as_ref()[..KEY_ID_BYTES]) });
    let part = |value: &Value| URL_SAFE_NO_PAD.encode(value.to_string());
    let input = format!("{}.{}", part(&header), part(&payload));
    let signature = URL_SAFE_NO_PAD.encode(key.sign(input.as_bytes()));
    format!("{input}.{signature}")
}

/// ROME VI's home with one version, signed.
fn install(root: &Path, this: &Path) {
    let folder = root.join("home").join("versions").join(VERSION);
    let files = files_of(this, VERSION);
    for (path, bytes) in &files {
        let at = folder.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, bytes).unwrap();
    }
    std::fs::write(folder.join("manifest.jws"), manifest(&files, VERSION, b"")).unwrap();
}

/// The portal's newer version: its place in the list, its manifest and its package.
fn newer(this: &Path) -> Release {
    let files = files_of(this, NEWER);
    let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
    for (path, bytes) in &files {
        zip.start_file(path, zip::write::SimpleFileOptions::default())
            .unwrap();
        zip.write_all(bytes).unwrap();
    }
    let package = zip.finish().unwrap().into_inner();
    Release {
        listed: json!([{ "id": "m", "product": "mod", "channel": "release", "platform": "windows",
            "version": NEWER, "file_name": PACKAGE, "size": package.len(),
            "sha256": sha256(&package) }]),
        manifest: manifest(&files, NEWER, &package),
        package,
    }
}

fn sha256(bytes: &[u8]) -> String {
    hex(ring::digest::digest(&ring::digest::SHA256, bytes).as_ref())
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
    std::fs::write(at("runtime/mods/romevi.dll"), OLD_FIRST).unwrap();
    std::fs::write(at("runtime/mods/fps.dll"), "theirs").unwrap();
    std::fs::write(at("player/title/settings.ini"), "fps = 60").unwrap();
    std::fs::write(at("player/title/story"), "the player's").unwrap();
    std::fs::create_dir_all(at("player/title/answers/v1")).unwrap();
    std::fs::write(at("player/title/answers/v1/blob"), "answered").unwrap();
    install(&root, this);
    sign_in(&at("roaming"));
    let portal = portal(newer(this));
    let discord = Discord::start();
    let running = start_server(&server);

    let first = Command::new(&program)
        .args(ARGUMENTS)
        .current_dir(at("runtime"))
        .env(ROOT, &root)
        .env(LAUNCHER, env!("CARGO_BIN_EXE_romevi"))
        .env(SAVES, at("player"))
        .env("STANDIN_PROTOCOL", PROTOCOL)
        .env("ROMEVI_PORTAL_URL", &portal)
        .env("ROMEVI_TEST_DISCORD", &discord.pipe)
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

    // A newer version of ROME VI comes while the game runs, and is not used before its next start.
    let attached = || whole.call("snapshot", json!({}))["play"]["attached"].clone();
    wait("the newer version", || {
        (attached()["update"]["state"] == "ready").then_some(())
    });
    assert_eq!(attached()["update"]["version"], NEWER);
    assert_eq!(attached()["version"], VERSION);

    // In single player ROME VI listens to Discord and shows nothing.
    wait("a program that speaks to Discord", || {
        (discord.connections() == 1).then_some(())
    });
    assert!(discord.shown().iter().all(Value::is_null));

    // Not with the other mod; without it once the player agreed.
    let asked = whole.act("play", "join_local");
    assert_eq!(asked["next"], "other_mods");
    assert_eq!(names(&asked["mods"]), ["fps.dll"]);
    whole.act("play", "hold_mods_back");
    assert_eq!(whole.act("play", "join_local")["next"], "switching");
    let online = whole.joined(2);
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
    assert_eq!(
        std::fs::read_to_string(saves.join(ANSWERS).join("v1/blob")).unwrap(),
        "answered"
    );
    assert!(!saves.join("title/story").exists() && !saves.join("never").exists());
    assert_eq!(whole.call("snapshot", json!({}))["play"]["address"], SERVER);

    assert_eq!(attached()["version"], NEWER);
    // A server that is not listed shows nothing of itself.
    let last = || discord.shown().last().cloned().unwrap_or_default();
    wait("the presence on a server", || {
        (last()["details"] == "Playing online").then_some(())
    });
    assert!(last()["party"].is_null() && last()["secrets"].is_null());

    // Back to single player with every mod.
    assert_eq!(whole.act("play", "leave_server")["next"], "leaving");
    let again = whole.game(3);
    for same in ["mods", "saves", "server", "arguments"] {
        assert_eq!(again[same], single[same], "{same}");
    }
    assert_eq!(whole.call("snapshot", json!({}))["play"]["address"], "");
    wait("no presence in single player", || {
        last().is_null().then_some(())
    });

    // The player presses Join in Discord: the game opens the overlay, which goes on with it.
    assert_eq!(read(&root.join(OPEN)), Some(json!(0)));
    wait("a program that listens for a join", || {
        (discord.connections() == 1).then_some(())
    });
    discord.press_join(&format!("romevi-join:{LISTED}"));
    wait("the overlay called up", || {
        (read(&root.join(OPEN)) == Some(json!(1))).then_some(())
    });
    assert_eq!(attached()["invited"], true);
    let link = whole.call("take_link", json!({}));
    assert_eq!(link, json!({ "id": LISTED, "join": true }));
    assert_eq!(attached()["invited"], false);
    // The game has only just started: which mods are in it is said a moment later.
    wait("the mods found", || {
        (!attached()["found"].is_null()).then_some(())
    });
    let join = json!({ "action": { "area": "play", "type": "join_server", "id": LISTED } });
    assert_eq!(whole.call("act", join.clone())["next"], "other_mods");
    whole.act("play", "hold_mods_back");
    assert_eq!(whole.call("act", join)["next"], "switching");
    let listed = whole.joined(4);
    assert_eq!(listed["joined"]["ok"], true, "{listed}");
    wait("the server in Discord", || {
        (last()["details"] == LISTED_NAME).then_some(())
    });
    assert_eq!(last()["party"]["id"], LISTED);
    assert_eq!(last()["secrets"]["join"], format!("romevi-join:{LISTED}"));

    // The server is killed: its lease says so before the game does, and Discord shows nothing of it.
    let connection = || whole.call("snapshot", json!({}))["play"]["connection"].clone();
    let is = |state: &str| {
        wait(&format!("the connection: {state}"), || {
            (connection()["state"] == state).then_some(())
        });
    };
    let says = |now: Value| put(&root.join(SAYS), &now);
    let asks = |request: Value| {
        let _ = std::fs::remove_file(root.join(ASKED));
        put(&root.join(ASKS), &request);
        wait("the launcher's answer", || read(&root.join(ASKED)))
    };
    says(json!({ "connection": "connected" }));
    is("connected");
    drop(running);
    is("lost");
    wait("nothing in Discord of a lost server", || {
        last().is_null().then_some(())
    });
    says(json!({ "connection": "lost", "seconds_left": 42 }));
    wait("the seconds the game still tries", || {
        (connection()["seconds_left"].as_u64()? <= 42).then_some(())
    });

    // It is back in time: the same run of the game is on it again.
    let running = start_server(&server);
    let rejoins = json!({ "op": "join", "address": SERVER, "role": "guest", "protocol": PROTOCOL });
    assert_eq!(asks(rejoins)["ok"], true);
    says(json!({ "connection": "connected" }));
    is("connected");
    wait("the server in Discord again", || {
        (last()["details"] == LISTED_NAME).then_some(())
    });
    assert_eq!(std::fs::read_dir(root.join(RUNS)).unwrap().count(), 4);

    // It is not back in time: the game goes back to single player, and the player reads why there.
    drop(running);
    says(json!({ "connection": "lost", "seconds_left": 1 }));
    let lost = asks(json!({ "op": "server-lost", "reason": LOST }));
    assert_eq!(lost["ok"], true, "{lost}");
    let again = whole.game(5);
    assert_eq!(again["mods"], single["mods"]);
    assert_eq!(again["server"], Value::Null);
    let play = wait("why the game is in single player", || {
        let play = whole.call("snapshot", json!({}))["play"].clone();
        play["switch_error"].is_object().then_some(play)
    });
    assert_eq!(play["switch_error"]["text"], LOST);
    assert_eq!(
        (&play["address"], &play["connection"]),
        (&json!(""), &Value::Null)
    );
    wait("nothing in Discord in single player", || {
        last().is_null().then_some(())
    });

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
    // ROME VI's own first DLL is the newer version's now.
    assert_eq!(holds("runtime/mods/romevi.dll"), NEW_FIRST);
    assert_eq!(discord.connections(), 0);
    assert_eq!(holds("player/title/story"), "the player's");
    assert_eq!(std::fs::read_dir(at("runtime/mods")).unwrap().count(), 2);
    let _ = std::fs::remove_dir_all(&root);
    println!("the launcher beside another's game: ok");
}
