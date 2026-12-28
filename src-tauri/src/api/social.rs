// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the overlay in the game (`src/social/`) may ask of the launcher: a table
//! of its own beside the window's commands. The overlay is the launcher's own page, but it runs
//! beside a game: installing, updating, changing and removing builds, folders on this PC and
//! Developer mode stay the window's, and are not in it.
//!
//! A command or an action that is new to the window is in neither the table nor the tests' list
//! of what is left out, and a test fails until someone decides.

use serde_json::Value;

/// The commands ([`super::commands`] and the window's `act`) the overlay may call, by name.
/// `clipboard` is the overlay's own: its engine has no clipboard to write to.
pub(crate) const COMMANDS: [&str; 20] = [
    "account_sign_in",
    "account_sign_out",
    "account_status",
    "act",
    "build_activity_feed",
    "clipboard",
    "lan_servers",
    "local_server",
    "log",
    "look_at_address",
    "profile_share",
    "profile_shares",
    "project_update_notes",
    "project_versions",
    "public_servers",
    "recent_addresses",
    "remembered",
    "snapshot",
    "social",
    "take_link",
];

/// The actions `act` takes from the overlay, by area.
pub(crate) const ACTIONS: [(&str, &[&str]); 3] = [
    // Quitting the game.
    ("library", &["stop"]),
    // Joining, and a server's page.
    (
        "play",
        &[
            "forget_address",
            "join_address",
            "join_answer",
            "join_lan",
            "join_local",
            "join_server",
            "leave_server",
            "hold_mods_back",
            "server_info",
        ],
    ),
    (
        "settings",
        &[
            "accept_telemetry_notice",
            "change_permission",
            "end_capture",
            "forget_server",
            "language_window",
            "set_discord_presence",
            "set_discord_server",
            "set_language",
            "set_settings",
            "set_system_languages",
            "sign_out_vice_mods",
            "take_permission_back",
        ],
    ),
];

/// The settings `set_settings` changes from the overlay: the others are about builds and this PC.
const SETTINGS: [&str; 2] = ["overlay", "voice"];

/// The calls of the portal's shared UI (`social`) that are Support's: the window and the portal have
/// it, the overlay does not.
const SUPPORT: [&str; 5] = [
    "tickets",
    "ticket",
    "openTicket",
    "replyToTicket",
    "closeTicket",
];

/// Whether the overlay may call `name` with `args`.
pub(crate) fn allowed(name: &str, args: &Value) -> bool {
    COMMANDS.contains(&name)
        && match name {
            "act" => action_allowed(&args["action"]),
            "social" => {
                !(args["call"]["name"].as_str()).is_some_and(|call| SUPPORT.contains(&call))
            }
            _ => true,
        }
}

fn action_allowed(action: &Value) -> bool {
    let (Some(area), Some(kind)) = (action["area"].as_str(), action["type"].as_str()) else {
        return false;
    };
    let listed = ACTIONS
        .iter()
        .any(|(known, kinds)| *known == area && kinds.contains(&kind));
    listed && (kind != "set_settings" || settings_allowed(&action["patch"]))
}

fn settings_allowed(patch: &Value) -> bool {
    patch.as_object().is_some_and(|fields| {
        fields
            .keys()
            .all(|setting| SETTINGS.contains(&setting.as_str()))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::collections::BTreeSet;

    /// The window's commands the overlay does not have, each for a reason.
    const LEFT_OUT: [&str; 7] = [
        // A secret is typed in the launcher's own window only.
        "save_vice_mods_token",
        // Developer mode.
        "agent_events",
        // Sharing a benchmark: after a session, in the window.
        "bench_send",
        // The in-game bar's window.
        "ingame_bar_do",
        "ingame_bar_info",
        // Adding a build.
        "probe_link",
        // The window's own glass.
        "window_look",
    ];

    /// The areas whose actions are all the window's: builds, their settings, files and saves, Developer
    /// mode, folders and links, the launcher's own update.
    const AREAS_LEFT_OUT: [&str; 10] = [
        "bench",
        "developer",
        "fix",
        // The game's own settings are its launcher's business (the owner, 2026-12-24).
        "game_settings",
        "install",
        "launch",
        "mods",
        "saves",
        // Folders, and links: the game is not left for a browser.
        "system",
        "updater",
    ];

    /// The actions left out of the areas the overlay has some of.
    const ACTIONS_LEFT_OUT: [(&str, &[&str]); 3] = [
        (
            "library",
            &[
                "add_download",
                "add_repo_link",
                "adopt_builds",
                "check_repo",
                "dismiss_import_error",
                "find_builds",
                "import_build_zip",
                "later",
                "refresh_projects",
                "remove_custom",
                "reset_personal_fps",
                "select",
                "set_custom_build",
                "set_favorite",
                "set_gpu_filter",
                "set_include_exact60_fps",
                "set_list_options",
                "set_project_notes",
                "set_spec",
                "trust_project",
            ],
        ),
        (
            "play",
            &[
                "cancel_autoplay",
                "confirm_preset",
                "open_own_launcher",
                "play",
                "play_single_player",
                "prepare_shaders",
                "set_project_shaders",
                "start_with_save",
                "warm",
            ],
        ),
        (
            "settings",
            &[
                "accept_notice",
                "acknowledge",
                "choose_cache_dir",
                "choose_install_dir",
                "choose_saves_dir",
                "confirm_move",
                "export_language_template",
                "get_nvidia_files",
                "import_language",
                "remove_language",
                "set_fsr_dll",
                "set_mac_runner",
                "set_save_protection",
                "set_update_warning",
                "use_default_cache_dir",
                "use_default_install_dir",
                "use_default_saves_dir",
            ],
        ),
    ];

    /// The commands the window registers (`window/mod.rs`, `generate_handler!`).
    fn registered() -> BTreeSet<String> {
        let window = include_str!("../window/mod.rs");
        let list = window
            .split_once("generate_handler![")
            .and_then(|(_, rest)| rest.split_once(']'))
            .expect("the window's list of commands")
            .0;
        list.split(',')
            .map(str::trim)
            .filter(|path| !path.is_empty())
            .map(|path| path.rsplit("::").next().unwrap().to_owned())
            .collect()
    }

    #[test]
    fn every_command_is_the_overlays_or_left_out() {
        let mut decided: BTreeSet<String> = COMMANDS
            .iter()
            .chain(&LEFT_OUT)
            .map(|name| (*name).to_owned())
            .collect();
        assert_eq!(decided.len(), COMMANDS.len() + LEFT_OUT.len(), "in one");
        assert!(decided.remove("clipboard"), "the overlay's own");
        assert_eq!(decided, registered());
    }

    #[test]
    fn every_action_is_the_overlays_or_left_out() {
        let samples = include_str!("../../tests/golden/actions.jsonl");
        for sample in samples.lines().filter(|line| !line.trim().is_empty()) {
            let action: Value = serde_json::from_str(sample).unwrap();
            let area = action["area"].as_str().unwrap().to_owned();
            let kind = action["type"].as_str().unwrap().to_owned();
            let within = |lists: &[(&str, &[&str])]| {
                lists
                    .iter()
                    .any(|(known, kinds)| *known == area && kinds.contains(&kind.as_str()))
            };
            let left_out = AREAS_LEFT_OUT.contains(&area.as_str()) || within(&ACTIONS_LEFT_OUT);
            assert!(
                within(&ACTIONS) != left_out,
                "{area}/{kind}: decide whether the overlay may ask for it, in one list"
            );
            if left_out {
                assert!(
                    !allowed("act", &json!({ "action": action })),
                    "{area}/{kind}"
                );
            }
        }
    }

    #[test]
    fn the_overlay_changes_its_own_settings_and_no_builds() {
        let patch = |patch: Value| json!({ "action": { "area": "settings", "type": "set_settings", "patch": patch } });
        assert!(allowed("act", &patch(json!({ "voice": {} }))));
        assert!(allowed("act", &patch(json!({ "overlay": {} }))));
        assert!(!allowed("act", &patch(json!({ "launch_args": "x" }))));
        let both = json!({ "voice": {}, "proxy_url": "x" });
        assert!(!allowed("act", &patch(both)));
        assert!(!allowed("act", &json!({ "action": { "area": "play" } })));
        assert!(!allowed("act", &Value::Null));
        assert!(!allowed("probe_link", &Value::Null));
        assert!(allowed("snapshot", &Value::Null));
    }

    #[test]
    fn support_is_not_in_the_overlay() {
        for call in SUPPORT {
            let call = json!({ "call": { "name": call, "id": "", "subject": "", "category": "", "body": "" } });
            // The name is one there is: a call renamed in the shared UI is noticed here.
            assert!(
                serde_json::from_value::<crate::online::social::Call>(call["call"].clone()).is_ok(),
                "{call}"
            );
            assert!(!allowed("social", &call), "{call}");
        }
        assert!(allowed("social", &json!({ "call": { "name": "friends" } })));
    }
}
