// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The overlay's calls, answered by the functions the window's commands are: the same arguments,
//! the same answers, held to the table in [`crate::api::social`].

use serde::de::DeserializeOwned;
use serde::Serialize;
use serde_json::Value;
use tauri::{AppHandle, Manager};
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::api::commands::{self, Shared};
use crate::api::social::allowed;
use crate::online::remembered::Start;

/// The argument `name` of a call, as the window would send it; one left out counts as null.
fn argument<Kind: DeserializeOwned>(args: &Value, name: &str) -> Result<Kind, Value> {
    serde_json::from_value(args[name].clone())
        .map_err(|error| Value::from(format!("{name}: {error}")))
}

/// A command's answer as the page gets it.
fn told<Answer: Serialize, Error: Serialize>(
    answer: Result<Answer, Error>,
) -> Result<Value, Value> {
    let unwritten = |failed: serde_json::Error| Value::from(failed.to_string());
    match answer {
        Ok(answer) => serde_json::to_value(answer).map_err(unwritten),
        Err(error) => Err(serde_json::to_value(error).unwrap_or_else(unwritten)),
    }
}

/// Puts `text` on the player's clipboard.
pub(super) fn copy(handle: &AppHandle, text: String) -> Result<(), String> {
    handle
        .clipboard()
        .write_text(text)
        .map_err(|error| error.to_string())
}

/// Answers the overlay's call `name`, or refuses one that is not the overlay's.
pub(super) async fn call(handle: AppHandle, name: &str, args: Value) -> Result<Value, Value> {
    if !allowed(name, &args) {
        return Err(format!("{name}: not for the overlay").into());
    }
    match name {
        "account_sign_in" => told(commands::account_sign_in().await),
        "account_sign_out" => told(commands::account_sign_out().await),
        "account_status" => told(commands::account_status().await),
        "act" => {
            let action = argument(&args, "action")?;
            told(crate::window::commands::act_from(action, handle, true).await)
        }
        #[cfg(feature = "updater")]
        "build_activity_feed" => told(commands::build_activity_feed(argument(&args, "id")?).await),
        "clipboard" => told(copy(&handle, argument(&args, "text")?)),
        "lan_servers" => told(commands::lan_servers().await),
        "local_server" => told(commands::local_server().await),
        "look_at_address" => told(commands::look_at_address(argument(&args, "text")?).await),
        "recent_addresses" => told(commands::recent_addresses().await),
        "log" => {
            let (from, repo) = (argument(&args, "from")?, argument(&args, "repo")?);
            told(commands::log(from, repo, handle).await)
        }
        "profile_share" => {
            let (server, field) = (argument(&args, "server")?, argument(&args, "field")?);
            told(commands::profile_share(server, field, argument(&args, "allow")?).await)
        }
        "profile_shares" => told(commands::profile_shares().await),
        #[cfg(feature = "updater")]
        "project_update_notes" => {
            let repo = argument(&args, "repo")?;
            told(commands::project_update_notes(repo, handle.state::<Shared>()).await)
        }
        #[cfg(feature = "updater")]
        "project_versions" => {
            let repo = argument(&args, "repo")?;
            told(commands::project_versions(repo, handle.state::<Shared>()).await)
        }
        "public_servers" => {
            let (query, offset) = (argument(&args, "query")?, argument(&args, "offset")?);
            told(commands::public_servers(query, offset).await)
        }
        "remembered" => told(commands::remembered().await.map(Start::for_the_overlay)),
        "snapshot" => told(commands::snapshot(handle).await),
        // Only a Join pressed in Discord that waits for the overlay: links come to the window.
        "take_link" => {
            let waits = crate::online::links::waits_for_the_overlay();
            let link = waits.then(crate::online::links::take_link).flatten();
            told::<_, String>(Ok(link))
        }
        "social" => told(commands::social(argument(&args, "call")?).await),
        _ => Err(format!("{name}: no such call").into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_call_of_the_table_is_answered() {
        let source = include_str!("calls.rs");
        for name in crate::api::social::COMMANDS {
            assert!(source.contains(&format!("\"{name}\" =>")), "{name}");
        }
    }

    #[test]
    fn a_missing_argument_is_null_and_a_wrong_one_is_named() {
        let args = serde_json::json!({ "from": "x" });
        assert_eq!(argument::<Option<String>>(&args, "repo"), Ok(None));
        let refused = argument::<usize>(&args, "from").unwrap_err();
        assert!(refused.as_str().unwrap().starts_with("from: "));
    }
}
