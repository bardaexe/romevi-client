//! Discord Rich Presence: "In the launcher", or the build being played and for how long, on the
//! player's Discord profile, while Settings › General › "Show what I'm playing on Discord" is on.
//!
//! The launcher speaks to the Discord app over its local IPC (a named pipe on Windows, a socket
//! elsewhere: `platform::discord_ipc`) with Discord's framed JSON: a handshake (op 0) with the
//! application ID, then `SET_ACTIVITY` frames (op 1). No library, and nothing goes anywhere but
//! to the Discord app on this PC. Only listed projects are named; a custom build is "a custom
//! build", so a private repository never shows.
//!
//! One thread does the talking and waits on nothing the window or a job waits on. It connects
//! when Discord is there, tries again every [`RETRY`] while it is not, and sends the activity
//! again every [`RESEND`] so a Discord started or restarted later shows it too.
//!
//! Without [`brand::DISCORD_APP_ID`] the feature does nothing and its setting is hidden.

use std::io::{self, Read, Write};
use std::sync::{Condvar, Mutex};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::brand;

/// Discord's frame kinds.
const HANDSHAKE: u32 = 0;
const FRAME: u32 = 1;
const CLOSE: u32 = 2;
const PING: u32 = 3;
const PONG: u32 = 4;
/// The largest answer read; anything bigger is not Discord.
const MAX_FRAME: usize = 1 << 20;
/// How long an answer from Discord is waited for.
const REPLY_WAIT: Duration = Duration::from_secs(2);
/// How often a missing Discord is looked for again.
const RETRY: Duration = Duration::from_secs(20);
/// How often an unchanged activity is sent again (Discord allows 5 in 20 seconds).
const RESEND: Duration = Duration::from_secs(60);
/// Discord shows at most 128 characters of a line.
const LINE_MAX: usize = 120;

/// What the player is doing, as Discord is told.
#[derive(Clone, Debug, PartialEq)]
enum Doing {
    Launcher,
    /// A game plays: the listed project's name (none: a custom build), and since when (Unix
    /// seconds).
    Playing {
        name: Option<String>,
        since: u64,
    },
}

struct State {
    on: bool,
    doing: Doing,
    started: bool,
}

static STATE: Mutex<State> = Mutex::new(State {
    on: false,
    doing: Doing::Launcher,
    started: false,
});
static WAKE: Condvar = Condvar::new();

/// The feature exists in this build: it has a Discord application ID.
pub(crate) fn available() -> bool {
    !brand::DISCORD_APP_ID.trim().is_empty()
}

/// The player's setting: on shows the presence, off clears it and closes the connection. The
/// thread starts the first time it is turned on.
pub(crate) fn configure(on: bool) {
    if !available() {
        return;
    }
    let mut state = STATE.lock().unwrap();
    state.on = on;
    if on && !state.started {
        state.started = true;
        std::thread::Builder::new()
            .name("discord".into())
            .spawn(worker)
            .ok();
    }
    WAKE.notify_all();
}

/// A game started. `listed_name` is the project's name from the list, none for a custom build.
pub(crate) fn playing(listed_name: Option<&str>, since: u64) {
    set(Doing::Playing {
        name: listed_name.map(str::to_owned),
        since,
    });
}

/// The game ended: back to "In the launcher".
pub(crate) fn stopped_playing() {
    set(Doing::Launcher);
}

fn set(doing: Doing) {
    let mut state = STATE.lock().unwrap();
    if state.doing != doing {
        state.doing = doing;
        WAKE.notify_all();
    }
}

fn worker() {
    let mut link: Option<Link> = None;
    // The activity last shown, and when.
    let mut shown: Option<(String, Instant)> = None;
    loop {
        let (on, doing) = {
            let state = STATE.lock().unwrap();
            (state.on, state.doing.clone())
        };
        if on {
            let wanted = activity(&doing);
            let text = wanted.to_string();
            let due = shown
                .as_ref()
                .is_none_or(|(last, at)| *last != text || at.elapsed() >= RESEND);
            if due {
                if link.is_none() {
                    link = Link::connect(brand::DISCORD_APP_ID.trim());
                }
                if let Some(l) = link.as_mut() {
                    match l.set_activity(Some(&wanted)) {
                        Ok(()) => shown = Some((text, Instant::now())),
                        Err(_) => (link, shown) = (None, None),
                    }
                }
            }
        } else if let Some(mut l) = link.take() {
            // Cleared at once; closing alone would clear it too, a little later.
            let _ = l.set_activity(None);
            shown = None;
        }
        let state = STATE.lock().unwrap();
        let _ = WAKE
            .wait_timeout_while(state, RETRY, |s| s.on == on && s.doing == doing)
            .unwrap();
    }
}

/// The activity Discord shows for `doing`, in the window's language.
fn activity(doing: &Doing) -> Value {
    use crate::i18n::localize;
    match doing {
        Doing::Launcher => json!({ "details": cut(&localize(msg_str!("In the launcher"))) }),
        Doing::Playing { name, since } => {
            let details = match name {
                Some(name) => localize(&msg!("Playing {name}")),
                None => localize(msg_str!("Playing a custom build")),
            };
            json!({
                "details": cut(&details),
                "timestamps": { "start": since },
            })
        }
    }
}

fn cut(text: &str) -> String {
    text.chars().take(LINE_MAX).collect()
}

/// One frame: its kind and length (little-endian), then the JSON.
fn encode(op: u32, body: &str) -> Vec<u8> {
    let mut frame = Vec::with_capacity(8 + body.len());
    frame.extend_from_slice(&op.to_le_bytes());
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(body.as_bytes());
    frame
}

/// A frame's kind and length from its 8-byte header.
fn decode_header(head: [u8; 8]) -> io::Result<(u32, usize)> {
    let op = u32::from_le_bytes([head[0], head[1], head[2], head[3]]);
    let len = u32::from_le_bytes([head[4], head[5], head[6], head[7]]) as usize;
    if len > MAX_FRAME {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    Ok((op, len))
}

/// A connection to the Discord app.
struct Link {
    stream: Box<dyn crate::platform::IpcStream>,
    sent: u64,
}

impl Link {
    /// The first Discord that answers the handshake, on IPC 0 to 9.
    fn connect(app_id: &str) -> Option<Link> {
        (0..10).find_map(|index| {
            let stream = crate::platform::discord_ipc(index, REPLY_WAIT)?;
            Link::handshake(stream, app_id).ok()
        })
    }

    fn handshake(stream: Box<dyn crate::platform::IpcStream>, app_id: &str) -> io::Result<Link> {
        let mut link = Link { stream, sent: 0 };
        link.send(HANDSHAKE, &json!({ "v": 1, "client_id": app_id }))?;
        // READY; a wrong ID gets a close frame, which `reply` turns into an error.
        link.reply()?;
        Ok(link)
    }

    /// Shows `activity`, or clears it with none.
    fn set_activity(&mut self, activity: Option<&Value>) -> io::Result<()> {
        self.sent += 1;
        let mut args = json!({ "pid": std::process::id() });
        if let Some(activity) = activity {
            args["activity"] = activity.clone();
        }
        let command = json!({
            "cmd": "SET_ACTIVITY",
            "args": args,
            "nonce": format!("{}-{}", std::process::id(), self.sent),
        });
        self.send(FRAME, &command)?;
        // Discord's answer; an "ERROR" event (a refused activity) keeps the connection.
        self.reply().map(drop)
    }

    fn send(&mut self, op: u32, body: &Value) -> io::Result<()> {
        self.stream.write_all(&encode(op, &body.to_string()))?;
        self.stream.flush()
    }

    /// The next answer, after any pings (answered). A close frame is an error.
    fn reply(&mut self) -> io::Result<Value> {
        loop {
            let mut head = [0u8; 8];
            self.stream.read_exact(&mut head)?;
            let (op, len) = decode_header(head)?;
            let mut body = vec![0u8; len];
            self.stream.read_exact(&mut body)?;
            match op {
                CLOSE => {
                    return Err(io::Error::new(
                        io::ErrorKind::ConnectionAborted,
                        "closed by Discord",
                    ))
                }
                PING => {
                    let body = String::from_utf8_lossy(&body).into_owned();
                    self.stream.write_all(&encode(PONG, &body))?;
                    self.stream.flush()?;
                }
                _ => return Ok(serde_json::from_slice(&body).unwrap_or(Value::Null)),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex as StdMutex};

    /// Discord's side: answers queued in, what the launcher wrote kept.
    struct FakeDiscord {
        answers: io::Cursor<Vec<u8>>,
        written: Arc<StdMutex<Vec<u8>>>,
    }

    impl Read for FakeDiscord {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.answers.read(buf)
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

    fn fake(
        answers: &[(u32, &str)],
    ) -> (Box<dyn crate::platform::IpcStream>, Arc<StdMutex<Vec<u8>>>) {
        let bytes = answers
            .iter()
            .flat_map(|(op, body)| encode(*op, body))
            .collect();
        let written = Arc::new(StdMutex::new(Vec::new()));
        let stream = FakeDiscord {
            answers: io::Cursor::new(bytes),
            written: written.clone(),
        };
        (Box::new(stream), written)
    }

    /// The frames in `bytes`, decoded.
    fn frames(bytes: &[u8]) -> Vec<(u32, Value)> {
        let mut out = Vec::new();
        let mut rest = bytes;
        while !rest.is_empty() {
            let (op, len) = decode_header(rest[..8].try_into().unwrap()).unwrap();
            out.push((op, serde_json::from_slice(&rest[8..8 + len]).unwrap()));
            rest = &rest[8 + len..];
        }
        out
    }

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
        let (stream, written) = fake(&[(FRAME, r#"{"evt":"READY"}"#)]);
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
    fn a_close_frame_ends_the_connection() {
        let (stream, _) = fake(&[(CLOSE, r#"{"code":4000,"message":"Invalid Client ID"}"#)]);
        assert!(Link::handshake(stream, "x").is_err());
    }

    #[test]
    fn set_activity_sends_the_pid_and_activity_and_answers_pings() {
        let (stream, written) = fake(&[
            (FRAME, r#"{"evt":"READY"}"#),
            (PING, r#"{"p":1}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
            (FRAME, r#"{"cmd":"SET_ACTIVITY"}"#),
        ]);
        let mut link = Link::handshake(stream, "1").unwrap();
        let shown = activity(&Doing::Launcher);
        link.set_activity(Some(&shown)).unwrap();
        link.set_activity(None).unwrap();
        let sent = frames(&written.lock().unwrap());
        assert_eq!(sent.len(), 4);
        let (op, set) = &sent[1];
        assert_eq!(*op, FRAME);
        assert_eq!(set["cmd"], "SET_ACTIVITY");
        assert_eq!(set["args"]["pid"], std::process::id());
        assert_eq!(set["args"]["activity"], shown);
        assert_eq!(sent[2], (PONG, json!({ "p": 1 })));
        // Off: the activity is left out, which clears it.
        assert!(sent[3].1["args"].get("activity").is_none());
        assert_ne!(set["nonce"], sent[3].1["nonce"]);
    }

    #[test]
    fn the_activity_names_only_listed_projects_and_times_the_game() {
        assert_eq!(
            activity(&Doing::Launcher),
            json!({ "details": "In the launcher" })
        );
        let listed = activity(&Doing::Playing {
            name: Some("VIctory".into()),
            since: 1_800_000_000,
        });
        assert_eq!(
            listed,
            json!({ "details": "Playing VIctory", "timestamps": { "start": 1_800_000_000u64 } })
        );
        let custom = activity(&Doing::Playing {
            name: None,
            since: 5,
        });
        assert_eq!(custom["details"], "Playing a custom build");
        assert_eq!(custom["timestamps"]["start"], 5);
        let long = activity(&Doing::Playing {
            name: Some("x".repeat(500)),
            since: 5,
        });
        assert_eq!(long["details"].as_str().unwrap().chars().count(), LINE_MAX);
    }
}
