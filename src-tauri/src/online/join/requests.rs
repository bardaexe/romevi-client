// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game's one-shot requests on its pipe ([`super::GameLink`]), and what the launcher
//! answers each: `join`, `leave`, `telemetry`, `telemetry-consent`, `voice-settings`, `offline`,
//! `profile-prompt`, `profile-answer`, `punch`, `portal`, `social`, `self-check`, `server-lost`, and
//! the switch's `switch` and `switch-state`
//! ([`crate::online::switch`]).
//!
//! `site-consent` and `site-answer` carry the player's answers about the server's pages reaching
//! sites on the web: the game asks what is decided every few seconds and sends each answer given
//! on its prompt, one site at a time ([`crate::online::sites`]).
//!
//! `assets-consent` and `assets-answer` carry the player's answer about the server's files that
//! arrive while the game plays ([`crate::online::asset_game`]).
//!
//! `capture-consent` and `capture-answer` do the same for a server taking screenshots of the player's
//! game and recording their microphone ([`crate::online::captures`]), one kind at a time;
//! `capture-taken` says that the server just took one. `capture-running` tells the recordings that run,
//! and its answer which are listed and which the player ended ([`crate::online::running_captures`]).
//!
//! A request that names no server belongs to one all the same. A `join` and its `punch` go to the
//! link's target, which a queued switch replaces at once. Telemetry tokens and the answers about
//! sites are of the server the game plays on, which changes only once the game says it `left`
//! the old one ([`LinkShared::playing`]): its last requests until then are still the old server's.

use std::collections::BTreeMap;
use std::sync::atomic::Ordering;

use serde::Deserialize;
use serde_json::{json, Value};

use super::{resolve, Lease, LinkShared};
use crate::online::captures;
use crate::online::choices::{voice_enabled, voice_settings};
use crate::online::running_captures;
use crate::online::sites;
use crate::online::switch::{GameSays, Target};

/// The longest offline reason from the game that is shown, in characters.
const OFFLINE_REASON_MAX_CHARS: usize = 300;

/// Why the launcher did not do what the game asked: a sentence, and for an answer the game acts
/// on, a code (`telemetry_disabled`, `portal_unreachable`, `server_silent`).
#[derive(Debug)]
pub(super) struct Refusal {
    pub error: String,
    pub code: Option<&'static str>,
    /// The player's own internet is down, as far as the system knows: told beside
    /// `portal_unreachable`, so the game can say which of the two it is.
    pub offline: bool,
}

impl Refusal {
    /// The game's answer: `code` and `offline` only when there is one to tell.
    pub(super) fn answer(&self) -> Value {
        let mut answer = json!({ "ok": false, "error": self.error });
        if let Some(code) = self.code {
            answer["code"] = code.into();
        }
        if self.offline {
            answer["offline"] = true.into();
        }
        answer
    }
}

impl From<String> for Refusal {
    fn from(error: String) -> Self {
        Self {
            error,
            code: None,
            offline: false,
        }
    }
}

impl From<&str> for Refusal {
    fn from(error: &str) -> Self {
        error.to_owned().into()
    }
}

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case")]
pub(super) enum GameRequest {
    /// Released games also send `"role": "guest"`, which is ignored; older ones no `protocol`.
    Join {
        address: String,
        protocol: Option<String>,
    },
    Leave {
        lease: String,
    },
    /// A telemetry token for the player on this server.
    Telemetry,
    /// Whether the game may record gameplay telemetry now.
    TelemetryConsent,
    /// The player's voice settings now (Settings › Voice), asked every second.
    VoiceSettings,
    /// The game is not on the server and closes: why, for the launcher to show.
    Offline {
        reason: String,
    },
    /// The profile prompt the player is asked now, with its words.
    ProfilePrompt,
    /// The player's answer to a profile prompt, given in the game.
    ProfileAnswer(crate::online::profiles::Answer),
    /// What the player decided about this server's pages reaching sites on the web (sites.rs).
    SiteConsent,
    /// The player's answer about one site, given in the game.
    SiteAnswer {
        site: String,
        allow: bool,
    },
    /// Whether the game may download the server's files it lacks now (asset_game.rs).
    AssetsConsent(crate::online::asset_game::Question),
    /// The player's answer about the server's files, given in the game.
    AssetsAnswer(crate::online::asset_game::GameAnswer),
    /// What the player decided about this server's screenshots and recordings (captures.rs).
    CaptureConsent,
    /// The player's answer about one kind of capture, given in the game.
    CaptureAnswer {
        kind: String,
        allow: bool,
        #[serde(default)]
        never_ask: bool,
    },
    /// Every recording of the player that runs now (running_captures.rs); none when the last ended.
    CaptureRunning {
        running: Vec<running_captures::Told>,
    },
    /// This server took a screenshot of the player's game just now.
    CaptureTaken,
    /// Where the game's socket is seen outside: the portal has the server knock on it.
    Punch {
        outside: String,
    },
    /// Whether the portal can be reached: asked before the game takes its seat back after a lost
    /// connection, since nobody joins a server while the portal is down.
    Portal,
    /// Whether the player chose another server, and what the game can do now.
    Switch(GameSays),
    /// The player's overlay: its key, and its program's links.
    Social(crate::online::overlay::Ask),
    /// What else is in a game that runs in another runtime, with ROME VI as a mod.
    SelfCheck(crate::online::attached::Found),
    /// The game is not on its server any more, for good: why, for the player. It asks to be taken
    /// back to single player.
    ServerLost {
        reason: String,
    },
    /// How far a switch got.
    SwitchState {
        id: u64,
        stage: String,
        #[serde(default)]
        reason: Option<String>,
    },
}

/// The code of a join refused because the server said nothing, or not in time.
const SERVER_SILENT_CODE: &str = "server_silent";

/// A join the launcher could not make: the portal's reason carries a code, so the game stops
/// trying again at once, and so does a silent server's, so that it does try again.
fn refused(error: String) -> Refusal {
    refused_as(error, crate::platform::offline)
}

/// [`refused`], with the system's word on the player's own internet (`offline`) asked only for
/// a portal that is down.
pub(super) fn refused_as(error: String, offline: impl FnOnce() -> bool) -> Refusal {
    let down = crate::online::preflight::is_portal_down(&error);
    let silent =
        || crate::online::preflight::is_server_silent(&error).then_some(SERVER_SILENT_CODE);
    let code = down
        .then_some(crate::online::preflight::PORTAL_DOWN_CODE)
        .or_else(silent);
    Refusal {
        error,
        code,
        offline: down && offline(),
    }
}

pub(super) fn handle(shared: &LinkShared, request: GameRequest) -> Result<Value, Refusal> {
    match request {
        GameRequest::Join { address, protocol } => join(shared, &address, protocol.as_deref()),
        GameRequest::Leave { lease } => {
            if let Ok(mut leases) = shared.leases.lock() {
                leases.remove(&lease);
            }
            Ok(Value::Null)
        }
        GameRequest::TelemetryConsent => Ok(json!({ "telemetry": shared.records() })),
        GameRequest::VoiceSettings => voice_settings().map_err(Refusal::from),
        GameRequest::Punch { outside } => {
            let target = shared.target();
            if target.punch.is_none() {
                return Err(msg_str!("This server is joined without punching.").into());
            }
            let outside = outside
                .parse()
                .map_err(|_| msg_str!("Could not join the server."))?;
            crate::online::punch::punch(&target.server_id, outside)?;
            Ok(Value::Null)
        }
        GameRequest::SiteConsent => Ok(sites::answers(&site_key(shared))),
        GameRequest::SiteAnswer { site, allow } => sites::answer(&site_key(shared), &site, allow)
            .map(|()| Value::Null)
            .map_err(Refusal::from),
        GameRequest::Social(ask) => crate::online::overlay::answer(ask).map_err(Refusal::from),
        GameRequest::SelfCheck(found) => {
            crate::online::attached::found(found);
            Ok(Value::Null)
        }
        GameRequest::AssetsConsent(question) => {
            let (key, name) = assets_server(shared);
            let server = crate::online::asset_prompt::Server {
                key: &key,
                name: &name,
            };
            Ok(crate::online::asset_game::consent(&server, &question))
        }
        GameRequest::AssetsAnswer(answer) => {
            let (key, name) = assets_server(shared);
            let server = crate::online::asset_prompt::Server {
                key: &key,
                name: &name,
            };
            crate::online::asset_game::answer(&server, &answer);
            Ok(Value::Null)
        }
        GameRequest::CaptureConsent => Ok(captures::answers(&site_key(shared))),
        GameRequest::CaptureAnswer {
            kind,
            allow,
            never_ask,
        } => captures::answer(&site_key(shared), &kind, allow, never_ask)
            .map(|()| Value::Null)
            .map_err(Refusal::from),
        GameRequest::CaptureRunning { running } => {
            Ok(running_captures::told(&site_key(shared), &running))
        }
        GameRequest::CaptureTaken => {
            captures::took_screenshot(&site_key(shared));
            Ok(Value::Null)
        }
        GameRequest::ProfilePrompt => Ok((shared.prompts.prompt)()),
        GameRequest::ProfileAnswer(answer) => {
            (shared.prompts.answer)(&answer)?;
            Ok(Value::Null)
        }
        GameRequest::Offline { reason } => {
            if let Ok(mut offline) = shared.offline.lock() {
                *offline = Some(words_of(&reason));
            }
            Ok(Value::Null)
        }
        GameRequest::ServerLost { reason } => {
            crate::online::attached::lost_server(shared, words_of(&reason))
                .map(|()| Value::Null)
                .map_err(Refusal::from)
        }
        GameRequest::Portal => {
            portal(&shared.playing(), crate::online::portal_reach::check).map(|()| Value::Null)
        }
        GameRequest::Telemetry => telemetry(shared),
        GameRequest::Switch(says) => {
            if says.in_world {
                shared.reached.in_world.store(true, Ordering::Release);
            }
            let consent = (shared.consent)();
            let answer = {
                let mut switching = shared.switching.lock().map_err(|e| e.to_string())?;
                switching.polled(says, consent, voice_enabled())
            };
            crate::online::connection::tell(shared.connection());
            Ok(answer)
        }
        GameRequest::SwitchState { id, stage, reason } => {
            let reason = reason.map(|reason| {
                let reason: String = reason.chars().filter(|c| !c.is_control()).collect();
                reason.chars().take(OFFLINE_REASON_MAX_CHARS).collect()
            });
            let mut switching = shared.switching.lock().map_err(|e| e.to_string())?;
            let answer = switching.told(id, &stage, reason)?;
            if let Some(target) = switching.left_for() {
                shared.now_on(&target);
            }
            Ok(answer)
        }
    }
}

/// The game's own words for the player, kept short and on one line.
fn words_of(reason: &str) -> String {
    let words: String = reason
        .chars()
        .filter(|c| !c.is_control())
        .take(OFFLINE_REASON_MAX_CHARS)
        .collect();
    words.trim().to_owned()
}

/// The key the player's answers about sites and screenshots are kept under for the server the game plays on.
fn site_key(shared: &LinkShared) -> String {
    let on = shared.playing();
    sites::key(&on.server_id, &on.server).to_owned()
}

/// The server the game plays on, for its files: the key its answers are kept under and its name
/// as the launcher knows it.
fn assets_server(shared: &LinkShared) -> (String, String) {
    let key = site_key(shared);
    // One without a portal page is named by its address: any other name is the server's own word.
    let listed = !shared.playing().server_id.is_empty();
    let name = if listed {
        sites::name_of(&key).unwrap_or_else(|| key.clone())
    } else {
        key.clone()
    };
    (key, name)
}

/// Ends the leases still held on the server the game was on, when it joins another one
/// (`target`): the game gives them back itself, but goes on when that fails. Before the join, so
/// that their end does not take the new lease's profile prompts and player count with it.
pub(super) fn end_old_leases(shared: &LinkShared, target: &Target) {
    if shared.playing().server.eq_ignore_ascii_case(&target.server) {
        return;
    }
    let old = shared
        .leases
        .lock()
        .map(|mut leases| std::mem::take(&mut *leases));
    // Each closes as it is dropped, with the list free again.
    drop(old);
}

/// Keeps `lease`, the one the game joins with now. A game holds one at a time: any other is of a
/// join whose answer it no longer waited for, or one it could not give back. Those end on a
/// thread of their own, as a server that is gone would hold up the answer.
fn keep_only(shared: &LinkShared, lease: Lease) -> Result<(), Refusal> {
    let kept = BTreeMap::from([(lease.token.clone(), lease)]);
    let mut leases = shared.leases.lock().map_err(|e| e.to_string())?;
    let old = std::mem::replace(&mut *leases, kept);
    drop(leases);
    if !old.is_empty() {
        let _ = std::thread::Builder::new()
            .name("romevi-old-lease".into())
            .spawn(move || drop(old));
    }
    Ok(())
}

/// The game joins the server its link goes to now (the one it was started for, or the one a
/// switch named): the launcher joins for it, with the game's protocol checked.
fn join(shared: &LinkShared, address: &str, protocol: Option<&str>) -> Result<Value, Refusal> {
    let target = shared.target();
    if target.server.is_empty() {
        return Err(msg_str!("Choose a server in ROME VI first.").into());
    }
    if !address.eq_ignore_ascii_case(&target.server) {
        return Err(
            msg_str!("The game asked for another server than the one it was started for.").into(),
        );
    }
    end_old_leases(shared, &target);
    let (id, pinned, stun) = (
        &target.server_id,
        target.key.as_deref(),
        target.punch.as_deref(),
    );
    let joined = (shared.join)(resolve(address)?, id, pinned, protocol, stun).map_err(refused)?;
    // A game that joins is on this server from now on, whatever it told of a switch.
    shared.now_on(&target);
    // A key the portal named for the next join (the game joins again after a server restart);
    // a server on this PC is looked at with loopback trust each time.
    if pinned.is_some() {
        let mut now = shared.target.lock().map_err(|e| e.to_string())?;
        if now.server == target.server {
            now.key = Some(joined.link.key().to_string());
        }
    }
    let token = joined.lease.as_ref().map(|l| l.token.clone());
    if let Some(lease) = joined.lease {
        keep_only(shared, lease)?;
    }
    shared.reached.joined.store(true, Ordering::Release);
    let answer = json!({ "name": joined.signed.name, "ticket": joined.signed.ticket,
        "lease": token, "key": joined.link.key().to_string() });
    Ok(crate::online::punch::with_punch(answer, stun))
}

/// Whether the game may try its seat on `on` again: refused as a join is while the portal is down
/// (`check`). A server without a portal id (one on this PC) needs no portal for it.
pub(super) fn portal(
    on: &Target,
    check: impl FnOnce() -> Result<(), String>,
) -> Result<(), Refusal> {
    if on.server_id.is_empty() {
        return Ok(());
    }
    check().map_err(refused)
}

/// A telemetry token for the player on the server the game plays on.
fn telemetry(shared: &LinkShared) -> Result<Value, Refusal> {
    use crate::online::account::TelemetryRefused;
    // Single player, no accepted notice, or Developer mode is on: no token, and the portal is not asked.
    // The game stops for the session and drops what it holds, as when the portal says it is off.
    if !shared.records() {
        return Err(Refusal {
            error: msg_str!("Gameplay telemetry is off in the launcher.").into(),
            code: Some("telemetry_disabled"),
            offline: false,
        });
    }
    // Only the server the game plays on; the token names it.
    let server_id = shared.playing().server_id;
    if server_id.is_empty() {
        return Err(msg_str!("The launcher does not know this server's ROME VI id.").into());
    }
    match (shared.telemetry)(&server_id) {
        Ok(value) => Ok(value),
        Err(TelemetryRefused::Disabled(error)) => Err(Refusal {
            error,
            code: Some("telemetry_disabled"),
            offline: false,
        }),
        Err(TelemetryRefused::SignedOut) => {
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(TelemetryRefused::Failed(error)) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_games_capture_requests_are_read() {
        let ask: GameRequest = serde_json::from_value(json!({ "op": "capture-consent" })).unwrap();
        assert!(matches!(ask, GameRequest::CaptureConsent));
        let answer = json!({ "op": "capture-answer", "kind": "screenshots", "allow": false,
            "never_ask": true });
        let GameRequest::CaptureAnswer {
            kind,
            allow,
            never_ask,
        } = serde_json::from_value(answer).unwrap()
        else {
            panic!("not a capture answer");
        };
        assert_eq!(
            (kind.as_str(), allow, never_ask),
            ("screenshots", false, true)
        );
        let taken = serde_json::from_value(json!({ "op": "capture-taken" })).unwrap();
        assert!(matches!(taken, GameRequest::CaptureTaken));
        let running = json!({ "op": "capture-running",
            "running": [{ "id": 4, "kind": "microphone", "seconds": 2 }] });
        let GameRequest::CaptureRunning { running } = serde_json::from_value(running).unwrap()
        else {
            panic!("not the recordings that run");
        };
        assert_eq!((running[0].id, running[0].seconds), (4, 2));
        // `never_ask` may be left out.
        let short = json!({ "op": "capture-answer", "kind": "microphone", "allow": true });
        let read: GameRequest = serde_json::from_value(short).unwrap();
        assert!(matches!(
            read,
            GameRequest::CaptureAnswer {
                never_ask: false,
                ..
            }
        ));
    }
}
