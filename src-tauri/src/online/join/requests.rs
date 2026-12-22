// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a game asks the launcher on its pipe, one request a line, and the answers (join.rs).
//!
//! `site-consent` and `site-answer` carry the player's answers about the server's pages reaching
//! sites on the web: the game asks what is decided every few seconds and sends each answer given
//! on its prompt, one site at a time ([`crate::online::sites`]).

use super::{resolve, voice_settings, LinkShared, Refusal};
use crate::online::sites;
use serde::Deserialize;
use serde_json::{json, Value};
use std::sync::atomic::Ordering;

/// One request of a game on its pipe, by its `op`.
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
    /// Whether the player allows gameplay telemetry now.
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
    /// Where the game's socket is seen outside: the portal has the server knock on it.
    Punch {
        outside: String,
    },
}

/// The longest offline reason from the game that is shown, in characters.
const OFFLINE_REASON_MAX_CHARS: usize = 300;

/// A join the launcher could not make: the portal's reason carries a code, so the game stops
/// trying again at once.
fn refused(error: String) -> Refusal {
    let down = crate::online::preflight::is_portal_down(&error);
    let code = down.then_some(crate::online::preflight::PORTAL_DOWN_CODE);
    Refusal { error, code }
}

pub(super) fn handle(shared: &LinkShared, request: GameRequest) -> Result<Value, Refusal> {
    match request {
        GameRequest::Join { address, protocol } => join_request(shared, &address, protocol),
        GameRequest::Leave { lease } => {
            if let Ok(mut leases) = shared.leases.lock() {
                leases.remove(&lease);
            }
            Ok(Value::Null)
        }
        GameRequest::TelemetryConsent => Ok(json!({ "telemetry": (shared.consent)() })),
        GameRequest::VoiceSettings => voice_settings().map_err(Refusal::from),
        GameRequest::Punch { outside } => {
            if shared.punch.get().is_none() {
                return Err(msg_str!("This server is joined without punching.").into());
            }
            let outside = outside
                .parse()
                .map_err(|_| msg_str!("Could not join the server."))?;
            crate::online::punch::punch(&shared.server_id, outside)?;
            Ok(Value::Null)
        }
        GameRequest::SiteConsent => Ok(sites::answers(site_key(shared))),
        GameRequest::SiteAnswer { site, allow } => sites::answer(site_key(shared), &site, allow)
            .map(|()| Value::Null)
            .map_err(Refusal::from),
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
        GameRequest::Telemetry => telemetry_request(shared),
    }
}

/// The key the player's answers about sites are kept under for this game's server.
fn site_key(shared: &LinkShared) -> &str {
    sites::key(&shared.server_id, &shared.server)
}

/// The game's join.
fn join_request(
    shared: &LinkShared,
    address: &str,
    protocol: Option<String>,
) -> Result<Value, Refusal> {
    // The game joins only the server it was started for.
    if !address.eq_ignore_ascii_case(&shared.server) {
        return Err(
            msg_str!("The game asked for another server than the one it was started for.").into(),
        );
    }
    let pinned = shared.server_key.lock().map_err(|e| e.to_string())?.clone();
    let (id, pinned, protocol) = (&shared.server_id, pinned.as_deref(), protocol.as_deref());
    let joined = (shared.join)(resolve(address)?, id, pinned, protocol).map_err(refused)?;
    // A key the portal named for the next join (the game joins again after a server
    // restart); a server on this PC is looked at with loopback trust each time.
    if pinned.is_some() {
        *shared.server_key.lock().map_err(|e| e.to_string())? = Some(joined.link.key().to_string());
    }
    let token = joined.lease.as_ref().map(|l| l.token.clone());
    if let Some(lease) = joined.lease {
        let mut leases = shared.leases.lock().map_err(|e| e.to_string())?;
        leases.insert(lease.token.clone(), lease);
    }
    shared.reached.joined.store(true, Ordering::Release);
    let answer = json!({ "name": joined.signed.name, "ticket": joined.signed.ticket,
        "lease": token, "key": joined.link.key().to_string() });
    Ok(crate::online::punch::with_punch(
        answer,
        shared.punch.get().map(Vec::as_slice),
    ))
}

/// A telemetry token for the player on this server, from the portal.
fn telemetry_request(shared: &LinkShared) -> Result<Value, Refusal> {
    use crate::online::account::TelemetryRefused;
    // The player turned it off: no token, and the portal is not asked. The game stops
    // for the session and drops what it holds, as when the portal says it is off.
    if !(shared.consent)() {
        return Err(Refusal {
            error: msg_str!("You turned gameplay telemetry off in the launcher.").into(),
            code: Some("telemetry_disabled"),
        });
    }
    // Only the server the game was started for; the token names it.
    if shared.server_id.is_empty() {
        return Err(msg_str!("The launcher does not know this server's ROME VI id.").into());
    }
    match (shared.telemetry)(&shared.server_id) {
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
