// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game's one-shot requests on its pipe ([`super::join::GameLink`]), and what the launcher
//! answers each: `join`, `leave`, `telemetry`, `telemetry-consent`, `voice-settings`, `offline`,
//! `profile-prompt`, `profile-answer`, `punch`, and the switch's `switch` and `switch-state`
//! ([`super::switch`]).

use std::sync::atomic::Ordering;

use serde::Deserialize;
use serde_json::{json, Value};

use super::choices::{voice_enabled, voice_settings};
use super::join::{resolve, LinkShared};
use super::switch::GameSays;

/// The longest offline reason from the game that is shown, in characters.
const OFFLINE_REASON_MAX_CHARS: usize = 300;

/// Why the launcher did not do what the game asked: a sentence, and for an answer the game acts
/// on, a code (`telemetry_disabled`, `portal_unreachable`).
#[derive(Debug)]
pub(super) struct Refusal {
    pub error: String,
    pub code: Option<&'static str>,
}

impl From<String> for Refusal {
    fn from(error: String) -> Self {
        Self { error, code: None }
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
    ProfileAnswer(super::profiles::Answer),
    /// Where the game's socket is seen outside: the portal has the server knock on it.
    Punch {
        outside: String,
    },
    /// Whether the player chose another server, and what the game can do now.
    Switch(GameSays),
    /// How far a switch got.
    SwitchState {
        id: u64,
        stage: String,
        #[serde(default)]
        reason: Option<String>,
    },
}

/// A join the launcher could not make: the portal's reason carries a code, so the game stops
/// trying again at once.
fn refused(error: String) -> Refusal {
    let down = super::preflight::is_portal_down(&error);
    let code = down.then_some(super::preflight::PORTAL_DOWN_CODE);
    Refusal { error, code }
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
        GameRequest::TelemetryConsent => Ok(json!({ "telemetry": (shared.consent)() })),
        GameRequest::VoiceSettings => voice_settings().map_err(Refusal::from),
        GameRequest::Punch { outside } => {
            let target = shared.target();
            if target.punch.is_none() {
                return Err(msg_str!("This server is joined without punching.").into());
            }
            let outside = outside
                .parse()
                .map_err(|_| msg_str!("Could not join the server."))?;
            super::punch::punch(&target.server_id, outside)?;
            Ok(Value::Null)
        }
        GameRequest::ProfilePrompt => Ok((shared.prompts.prompt)()),
        GameRequest::ProfileAnswer(answer) => {
            (shared.prompts.answer)(&answer)?;
            Ok(Value::Null)
        }
        GameRequest::Offline { reason } => {
            // The game's own words for the player, kept short and on one line.
            let reason: String = reason
                .chars()
                .filter(|c| !c.is_control())
                .take(OFFLINE_REASON_MAX_CHARS)
                .collect();
            if let Ok(mut offline) = shared.offline.lock() {
                *offline = Some(reason.trim().to_owned());
            }
            Ok(Value::Null)
        }
        GameRequest::Telemetry => telemetry(shared),
        GameRequest::Switch(says) => {
            if says.in_world {
                shared.reached.in_world.store(true, Ordering::Release);
            }
            let consent = (shared.consent)();
            let mut switching = shared.switching.lock().map_err(|e| e.to_string())?;
            Ok(switching.polled(says, consent, voice_enabled()))
        }
        GameRequest::SwitchState { id, stage, reason } => {
            let reason = reason.map(|reason| {
                let reason: String = reason.chars().filter(|c| !c.is_control()).collect();
                reason.chars().take(OFFLINE_REASON_MAX_CHARS).collect()
            });
            let mut switching = shared.switching.lock().map_err(|e| e.to_string())?;
            Ok(switching.told(id, &stage, reason)?)
        }
    }
}

/// The game joins the server its link goes to now (the one it was started for, or the one a
/// switch named): the launcher joins for it, with the game's protocol checked.
fn join(shared: &LinkShared, address: &str, protocol: Option<&str>) -> Result<Value, Refusal> {
    let target = shared.target();
    if !address.eq_ignore_ascii_case(&target.server) {
        return Err(
            msg_str!("The game asked for another server than the one it was started for.").into(),
        );
    }
    let (id, pinned, stun) = (
        &target.server_id,
        target.key.as_deref(),
        target.punch.as_deref(),
    );
    let joined = (shared.join)(resolve(address)?, id, pinned, protocol, stun).map_err(refused)?;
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
        let mut leases = shared.leases.lock().map_err(|e| e.to_string())?;
        leases.insert(lease.token.clone(), lease);
    }
    shared.reached.joined.store(true, Ordering::Release);
    let answer = json!({ "name": joined.signed.name, "ticket": joined.signed.ticket,
        "lease": token, "key": joined.link.key().to_string() });
    Ok(super::punch::with_punch(answer, stun))
}

/// A telemetry token for the player on the server the link goes to now.
fn telemetry(shared: &LinkShared) -> Result<Value, Refusal> {
    use super::account::TelemetryRefused;
    // The player turned it off, or Developer mode is on: no token, and the portal is not asked. The game stops for the
    // session and drops what it holds, as when the portal says it is off.
    if !(shared.consent)() {
        return Err(Refusal {
            error: msg_str!("Gameplay telemetry is off in the launcher.").into(),
            code: Some("telemetry_disabled"),
        });
    }
    // Only the server the link goes to; the token names it.
    let server_id = shared.target().server_id;
    if server_id.is_empty() {
        return Err(msg_str!("The launcher does not know this server's ROME VI id.").into());
    }
    match (shared.telemetry)(&server_id) {
        Ok(value) => Ok(value),
        Err(TelemetryRefused::Disabled(error)) => Err(Refusal {
            error,
            code: Some("telemetry_disabled"),
        }),
        Err(TelemetryRefused::SignedOut) => {
            Err(msg_str!("Your sign-in has ended. Sign in again to play online.").into())
        }
        Err(TelemetryRefused::Failed(error)) => Err(error.into()),
    }
}
