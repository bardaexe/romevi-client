// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The connection to the Discord app on this PC: Discord's framed JSON over its local IPC
//! (`platform::discord_ipc`). A handshake (op 0) with the application ID, then `SET_ACTIVITY`
//! frames (op 1); Discord's pings are answered. After [`Link::subscribe`] Discord also tells of
//! joins on its own ([`Heard`]), read without waiting ([`Link::listen`]).

use std::io::{self, Read, Write};
use std::time::Duration;

use serde_json::{json, Value};

/// Discord's frame kinds.
const HANDSHAKE: u32 = 0;
pub(super) const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
/// The largest answer read; anything bigger is not Discord.
const MAX_FRAME: usize = 1 << 20;
/// A frame's header: its kind and its length, four bytes each.
const HEADER_LEN: usize = 8;
/// How long an answer from Discord is waited for.
const REPLY_WAIT: Duration = Duration::from_secs(2);
/// Discord's IPC numbers: `discord-ipc-0` to `discord-ipc-9`.
const IPC_INDEXES: std::ops::Range<u8> = 0..10;

/// Discord's event of a join the player accepted in Discord.
const JOIN: &str = "ACTIVITY_JOIN";
/// Discord's event of someone asking to join the player.
const JOIN_REQUEST: &str = "ACTIVITY_JOIN_REQUEST";
/// The most frames read in one [`Link::listen`], so a flood cannot hold the thread.
const MAX_FRAMES_AT_ONCE: usize = 32;

/// What Discord said on its own.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Heard {
    /// The player pressed Join on a friend's profile or an invite: the join secret, as a
    /// stranger may have written it.
    Join(String),
    /// Someone asks to join the player: their Discord user id.
    Asks(String),
    /// Discord refused one of the launcher's subscriptions or answers, with its reason.
    Refused(String),
}

/// Why no connection was made.
#[derive(Debug, PartialEq)]
pub(super) enum Missed {
    /// No Discord answered on any of its pipes (not running, or still starting).
    NoDiscord,
    /// Discord closed the handshake, with its reason: the application ID is not one of its
    /// applications.
    Refused(String),
}

/// One frame: its kind and length (little-endian), then the JSON.
fn encode(opcode: u32, body: &str) -> Vec<u8> {
    let mut frame = Vec::with_capacity(HEADER_LEN + body.len());
    frame.extend_from_slice(&opcode.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    frame
}

/// A frame's kind and length from its 8-byte header.
fn decode_header(head: [u8; HEADER_LEN]) -> io::Result<(u32, usize)> {
    let opcode = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    Ok((opcode, len))
}

/// Discord's reason in a close frame or an error event: `<code> <message>`.
fn reason(body: &Value) -> String {
    let message = body["message"].as_str().unwrap_or("no reason given");
    match body["code"].as_i64() {
        Some(code) => format!("{code} {message}"),
        None => message.to_owned(),
    }
}

/// A connection to the Discord app.
pub(super) struct Link {
    stream: Box<dyn crate::platform::DiscordStream>,
    /// The application it speaks as.
    pub(super) app: String,
    sent: u64,
    /// What Discord said while an answer was waited for, until [`Self::listen`] takes it.
    heard: Vec<Heard>,
}

impl Link {
    /// The first Discord that answers the handshake, on IPC 0 to 9.
    pub(super) fn connect(app_id: &str) -> Result<Link, Missed> {
        let mut missed = Missed::NoDiscord;
        for index in IPC_INDEXES {
            let Some(stream) = crate::platform::discord_ipc(index, REPLY_WAIT) else {
                continue;
            };
            match Link::handshake(stream, app_id) {
                Ok(link) => return Ok(link),
                Err(error) if error.kind() == io::ErrorKind::ConnectionRefused => {
                    missed = Missed::Refused(error.to_string());
                }
                Err(_) => {}
            }
        }
        Err(missed)
    }

    /// Says who speaks and reads Discord's READY. A wrong ID gets a close frame: an error of
    /// kind `ConnectionRefused` with Discord's reason.
    pub(super) fn handshake(
        stream: Box<dyn crate::platform::DiscordStream>,
        app_id: &str,
    ) -> io::Result<Link> {
        let mut link = Link {
            stream,
            app: app_id.to_owned(),
            sent: 0,
            heard: Vec::new(),
        };
        link.send(HANDSHAKE, &json!({ "v": 1, "client_id": app_id }))?;
        link.reply().map_err(|error| match error.kind() {
            io::ErrorKind::ConnectionAborted => {
                io::Error::new(io::ErrorKind::ConnectionRefused, error.to_string())
            }
            _ => error,
        })?;
        Ok(link)
    }

    /// Asks Discord to tell of joins. A Discord that refuses keeps showing the presence.
    pub(super) fn subscribe(&mut self) -> io::Result<()> {
        for event in [JOIN, JOIN_REQUEST] {
            let refused = self.command(json!({ "cmd": "SUBSCRIBE", "evt": event, "args": {} }))?;
            self.heard.extend(refused.map(Heard::Refused));
        }
        Ok(())
    }

    /// Lets the Discord user `user_id`, who asked to join, join.
    pub(super) fn let_in(&mut self, user_id: &str) -> io::Result<()> {
        let refused = self.command(json!({
            "cmd": "SEND_ACTIVITY_JOIN_INVITE",
            "args": { "user_id": user_id },
        }))?;
        self.heard.extend(refused.map(Heard::Refused));
        Ok(())
    }

    /// Shows `activity`, or clears it with none. Ok(Some(reason)): Discord answered with an
    /// error event, refusing the activity; the connection stays.
    pub(super) fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<Option<String>> {
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity.clone();
        }
        self.command(json!({ "cmd": "SET_ACTIVITY", "args": args }))
    }

    /// What Discord said since the last time, without waiting for more. An error: it is gone.
    pub(super) fn listen(&mut self) -> io::Result<Vec<Heard>> {
        for _ in 0..MAX_FRAMES_AT_ONCE {
            let mut first = [0u8; 1];
            match self.stream.read_ready(&mut first) {
                Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
                // A late answer to nothing asked now is passed over.
                Ok(_) => drop(self.frame(Some(first[0]))?),
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                Err(error) => return Err(error),
            }
        }
        Ok(std::mem::take(&mut self.heard))
    }

    /// Sends `command` and reads its answer: Discord's reason when it refused.
    fn command(&mut self, mut command: Value) -> io::Result<Option<String>> {
        self.sent += 1;
        command["nonce"] = format!("{}-{}", std::process::id(), self.sent).into();
        self.send(FRAME, &command)?;
        let answer = self.reply()?;
        Ok((answer["evt"] == "ERROR").then(|| reason(&answer["data"])))
    }

    fn send(&mut self, opcode: u32, body: &Value) -> io::Result<()> {
        self.stream.write_all(&encode(opcode, &body.to_string()))?;
        self.stream.flush()
    }

    /// The next answer, after any pings (answered) and joins (kept). A close frame is an error
    /// of kind `ConnectionAborted` with Discord's reason.
    fn reply(&mut self) -> io::Result<Value> {
        loop {
            if let Some(answer) = self.frame(None)? {
                return Ok(answer);
            }
        }
    }

    /// Reads one frame, whose first byte may be read already: an answer, or none when it was a
    /// ping or a join.
    fn frame(&mut self, first: Option<u8>) -> io::Result<Option<Value>> {
        let mut head = [0u8; HEADER_LEN];
        let read = usize::from(first.is_some());
        head[0] = first.unwrap_or_default();
        self.stream.read_exact(&mut head[read..])?;
        let (opcode, len) = decode_header(head)?;
        let mut body = vec![0u8; len];
        self.stream.read_exact(&mut body)?;
        if opcode == PING {
            let body = String::from_utf8_lossy(&body).into_owned();
            self.stream.write_all(&encode(PONG, &body))?;
            self.stream.flush()?;
            return Ok(None);
        }
        let body: Value = serde_json::from_slice(&body).unwrap_or(Value::Null);
        if opcode == CLOSE {
            return Err(io::Error::new(
                io::ErrorKind::ConnectionAborted,
                reason(&body),
            ));
        }
        if body["cmd"] != "DISPATCH" {
            return Ok(Some(body));
        }
        let text = |value: &Value| value.as_str().map(str::to_owned);
        match body["evt"].as_str() {
            Some(JOIN) => {
                let secret = text(&body["data"]["secret"]);
                self.heard.extend(secret.map(Heard::Join));
            }
            Some(JOIN_REQUEST) => {
                let user = text(&body["data"]["user"]["id"]);
                self.heard.extend(user.map(Heard::Asks));
            }
            _ => return Ok(Some(body)),
        }
        Ok(None)
    }
}

/// A Discord in memory for the tests: its answers queued in, what the launcher wrote kept.
#[cfg(test)]
pub(super) mod fake {
    use super::*;
    use std::sync::{Arc, Mutex};

    /// What the launcher wrote to a fake Discord.
    pub(in super::super) type Written = Arc<Mutex<Vec<u8>>>;

    struct FakeDiscord {
        answers: io::Cursor<Vec<u8>>,
        written: Written,
    }

    impl Read for FakeDiscord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.answers.read(buf)
        }
    }

    impl crate::platform::DiscordStream for FakeDiscord {
        fn read_ready(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.answers.read(buf)? {
                0 => Err(io::ErrorKind::WouldBlock.into()),
                read => Ok(read),
            }
        }
    }

    impl Write for FakeDiscord {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            self.written.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    /// A stream that answers `answers` in turn, then reads end-of-file (Discord gone).
    pub(in super::super) fn stream(
        answers: &[(u32, &str)],
    ) -> (Box<dyn crate::platform::DiscordStream>, Written) {
        let bytes = answers
            .iter()
            .flat_map(|(opcode, body)| encode(*opcode, body))
            .collect();
        let written = Written::default();
        let discord = FakeDiscord {
            answers: io::Cursor::new(bytes),
            written: written.clone(),
        };
        (Box::new(discord), written)
    }

    /// A link that has had its READY, then answers `answers`.
    pub(in super::super) fn link(app: &str, answers: &[(u32, &str)]) -> (Link, Written) {
        let mut all = vec![(FRAME, r#"{"evt":"READY"}"#)];
        all.extend_from_slice(answers);
        let (stream, written) = stream(&all);
        (Link::handshake(stream, app).unwrap(), written)
    }

    /// The frames in `bytes`, decoded.
    pub(in super::super) fn frames(bytes: &[u8]) -> Vec<(u32, Value)> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let (opcode, len) = decode_header(rest[..HEADER_LEN].try_into().unwrap()).unwrap();
            out.push((
                opcode,
                serde_json::from_slice(&rest[HEADER_LEN..HEADER_LEN + len]).unwrap(),
            ));
            rest = &rest[HEADER_LEN + len..];
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::fake::{frames, stream};
    use super::*;

    #[test]
    fn a_frame_is_its_kind_and_length_little_endian_then_the_json() {
        let frame = encode(FRAME, r#"{"a":1}"#);
        assert_eq!(&frame[..4], &[1, 0, 0, 0]);
        assert_eq!(&frame[4..8], &[7, 0, 0, 0]);
        assert_eq!(&frame[8..], br#"{"a":1}"#);
        assert_eq!(
            decode_header(frame[..8].try_into().unwrap()).unwrap(),
            (FRAME, 7)
        );
    }

    #[test]
    fn an_oversized_frame_is_refused() {
        let mut head = [0u8; 8];
        head[4..].copy_from_slice(&((MAX_FRAME as u32) + 1).to_le_bytes());
        assert!(decode_header(head).is_err());
    }

    #[test]
    fn the_handshake_sends_the_app_id_and_reads_ready() {
        let (stream, written) = stream(&[(FRAME, r#"{"evt":"READY"}"#)]);
        Link::handshake(stream, "123456789012345678").unwrap();
        let sent = frames(&written.lock().unwrap());
        assert_eq!(
            sent,
            vec![(
                HANDSHAKE,
                json!({ "v": 1, "client_id": "123456789012345678" })
            )]
        );
    }

    #[test]
    fn a_close_frame_refuses_the_handshake_with_discords_reason() {
        let (closing, _) = stream(&[(CLOSE, r#"{"code":4000,"message":"Invalid Client ID"}"#)]);
        let Err(error) = Link::handshake(closing, "x") else {
            panic!("the handshake passed")
        };
        assert_eq!(error.kind(), io::ErrorKind::ConnectionRefused);
        assert_eq!(error.to_string(), "4000 Invalid Client ID");
        // Discord gone mid-handshake is no refusal.
        let (gone, _) = stream(&[]);
        let Err(error) = Link::handshake(gone, "x") else {
            panic!("the handshake passed")
        };
        assert_ne!(error.kind(), io::ErrorKind::ConnectionRefused);
    }

    #[test]
    fn set_activity_sends_the_pid_and_activity_and_answers_pings() {
        let (stream, written) = stream(&[
            (FRAME, r#"{"evt":"READY"}"#),
            (PING, r#"{"p":1}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
        ]);
        let mut link = Link::handshake(stream, "1").unwrap();
        let shown = json!({ "details": "In the launcher" });
        assert_eq!(link.set_activity(Some(&shown)).unwrap(), None);
        assert_eq!(link.set_activity(None).unwrap(), None);
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent.len(), 4);
        let (opcode, set) = &sent[1];
        assert_eq!(*opcode, FRAME);
        assert_eq!(set["cmd"], "SET_ACTIVITY");
        assert_eq!(set["args"]["pid"], std::process::id());
        assert_eq!(set["args"]["activity"], shown);
        assert_eq!(sent[2], (PONG, json!({ "p": 1 })));
        // Off: the activity is left out, which clears it.
        assert!(sent[3].1["args"].get("activity").is_none());
        assert_ne!(set["nonce"], sent[3].1["nonce"]);
    }

    #[test]
    fn joins_are_subscribed_to_and_heard_whenever_they_come() {
        let (stream, written) = stream(&[
            (FRAME, r#"{"cmd":"DISPATCH","evt":"READY"}"#),
            (
                FRAME,
                r#"{"cmd":"SUBSCRIBE","data":{"evt":"ACTIVITY_JOIN"}}"#,
            ),
            // Between a command and its answer.
            (
                FRAME,
                r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{"secret":"a secret"}}"#,
            ),
            (
                FRAME,
                r#"{"cmd":"SUBSCRIBE","evt":"ERROR","data":{"code":4006,"message":"no"}}"#,
            ),
            // On its own.
            (
                FRAME,
                r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN_REQUEST","data":{"user":{"id":"42"}}}"#,
            ),
            (PING, "{}"),
            (
                FRAME,
                r#"{"cmd":"DISPATCH","evt":"ACTIVITY_JOIN","data":{}}"#,
            ),
        ]);
        let mut link = Link::handshake(stream, "1").unwrap();
        link.subscribe().unwrap();
        assert_eq!(
            link.listen().unwrap(),
            vec![
                Heard::Join("a secret".into()),
                Heard::Refused("4006 no".into()),
                Heard::Asks("42".into()),
            ]
        );
        assert_eq!(link.listen().unwrap(), vec![], "each once");
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent[1].1["cmd"], "SUBSCRIBE");
        assert_eq!(sent[1].1["evt"], "ACTIVITY_JOIN");
        assert_eq!(sent[2].1["evt"], "ACTIVITY_JOIN_REQUEST");
        assert_eq!(sent[3].0, PONG);
    }

    #[test]
    fn letting_a_friend_in_names_them() {
        let (mut link, written) = super::fake::link("1", &[(FRAME, "{}")]);
        link.let_in("42").unwrap();
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent[1].1["cmd"], "SEND_ACTIVITY_JOIN_INVITE");
        assert_eq!(sent[1].1["args"], json!({ "user_id": "42" }));
    }

    #[test]
    fn a_refused_activity_gives_discords_reason_and_keeps_the_connection() {
        let refusal = r#"{"cmd":"SET_ACTIVITY","evt":"ERROR","data":{"code":4000,"message":"child \"activity\" fails"}}"#;
        let (stream, _) = stream(&[
            (FRAME, r#"{"evt":"READY"}"#),
            (FRAME, refusal),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
        ]);
        let mut link = Link::handshake(stream, "1").unwrap();
        let why = link.set_activity(Some(&json!({}))).unwrap();
        assert_eq!(why.as_deref(), Some("4000 child \"activity\" fails"));
        assert_eq!(link.set_activity(None).unwrap(), None);
    }

    /// Against the Discord app on this PC, which must be running: `cargo test real_discord --
    /// --ignored --nocapture`, with `ROMEVI_DISCORD_TEST_APP_ID` set to try an application.
    /// Prints what Discord answered; shows nothing on the profile (the link closes at once).
    #[test]
    #[ignore = "needs the Discord app running on this PC"]
    fn real_discord_answers_the_handshake() {
        let app = std::env::var("ROMEVI_DISCORD_TEST_APP_ID")
            .unwrap_or_else(|_| "100000000000000000".into());
        match Link::connect(&app) {
            Ok(link) => eprintln!("Discord accepted application {}", link.app),
            Err(missed) => {
                eprintln!("Discord did not connect application {app}: {missed:?}");
                assert_ne!(missed, Missed::NoDiscord, "no Discord answered");
            }
        }
    }
}
