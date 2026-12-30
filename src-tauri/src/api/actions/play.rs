// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Starting a build: play, join a server, single player, presets on start.

use crate::api::Outcome;
use crate::app::App;
use crate::app::Kind;
use crate::core::notify::Ctx;
use crate::core::text::project_key;
use crate::core::text::split_args;
use crate::online::attached::agree;
use crate::online::direct;
use crate::online::local::PORTS;
use crate::play::presets::{self, PlayPresetPicker};
use crate::play::standalone::asks_for_save;
use crate::projects::installed::project_installed;
use crate::projects::Project;
use crate::saves;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::PathBuf;

/// Starting a build: play, join a server, single player, presets on start.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum PlayAction {
    /// Play on open is done with: its countdown was cancelled, or the game was started.
    CancelAutoplay,
    /// The first step of Play: answers what to ask before the game starts.
    Play {
        repo: String,
    },
    /// Looks up one server on the portal by its id (Join, or a `romevi://connect/<id>` link):
    /// its name, players and whether it is running, for the window to confirm.
    ServerInfo {
        id: String,
    },
    /// Starts the game into a server: the installed channel build (`repo`, else the one the
    /// player is on: selected, else played last, else the safest installed) with its address.
    JoinServer {
        id: String,
        repo: Option<String>,
    },
    /// Joins the server running on this PC (romevi/local.rs) the way [`Action::JoinServer`]
    /// joins a listed one; refused when none answers now.
    JoinLocal {
        #[serde(default)]
        repo: Option<String>,
    },
    /// Joins a server on the home network at `address` (romevi/lan.rs), if it answers now.
    JoinLan {
        address: String,
        #[serde(default)]
        repo: Option<String>,
    },
    /// Joins the server Direct connect just looked at (`look_at_address`) at `address`; `agreed`
    /// is the fingerprint the player said yes to, where they had to be asked.
    JoinAddress(AddressJoin),
    /// Takes an address, and the key kept for it, off Direct connect's list.
    ForgetAddress {
        address: String,
    },
    /// Takes the game that plays on a server back to single player, asking nothing.
    LeaveServer,
    /// The player agreed to what the last join asked: that the game another launcher started restarts,
    /// without their other mods if there are any. `restart`: the window said that it restarts. The join is
    /// asked for again.
    HoldModsBack {
        #[serde(default)]
        restart: bool,
    },
    /// The player's answer to the question before a join (online/join_prompt.rs): the files, what the
    /// server may do, or no join.
    JoinAnswer(crate::online::join_prompt::Reply),
    /// Developer mode: starts the installed channel build `repo` as the plain game, without the
    /// framework, a server or the online mode, where its package offers that (features.json
    /// `single_player`): its options, settings, keys and shader cache as for Join.
    PlaySinglePlayer {
        repo: String,
    },
    /// A launch preset picked (or none: the current settings), then on to the saves.
    ConfirmPreset {
        repo: String,
        index: Option<usize>,
    },
    StartWithSave {
        repo: String,
        choice: SaveChoice,
    },
    Warm {
        repo: String,
    },
    /// A ROME VI build's shaders prepared ahead (its package's `prepare-shaders.ps1`).
    PrepareShaders {
        repo: String,
    },
    /// A ROME VI build's shader preparation: before each Play, and with the pipelines.
    SetProjectShaders {
        repo: String,
        before_play: bool,
        pipelines: bool,
    },
    /// Open the project's own launcher (Vesper's VesperLauncher), fetching it first if needed.
    OpenOwnLauncher {
        repo: String,
    },
}

/// Direct connect's join: the address looked at, and what the player agreed to.
#[derive(Deserialize)]
pub(crate) struct AddressJoin {
    pub address: String,
    #[serde(default)]
    pub agreed: Option<String>,
    #[serde(default)]
    pub repo: Option<String>,
}

/// No server is joined before the notice on what ROME VI records there is accepted; the window
/// asks for it first (`App::join_or_switch`).
pub(crate) const NEEDS_TELEMETRY_NOTICE: &str =
    msg_str!("Read and accept what ROME VI records on servers first.");

impl App {
    /// Play on open is done with: no countdown starts a game.
    fn cancel_autoplay(&mut self) -> Value {
        self.jobs.autoplay = crate::app::autoplay::Autoplay::Off;
        Value::Null
    }

    pub(super) fn act_play(&mut self, action: PlayAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            PlayAction::CancelAutoplay => self.cancel_autoplay(),
            PlayAction::ServerInfo { id } => json!(crate::online::servers::by_id(&id)?),
            PlayAction::JoinServer { id, repo } => self.join_listed(&id, repo.as_deref())?,
            PlayAction::JoinLocal { repo } => self.join_local(PORTS, repo.as_deref())?,
            PlayAction::JoinLan { address, repo } => self.join_lan(&address, repo.as_deref())?,
            PlayAction::JoinAddress(join) => self.join_address(&join)?,
            PlayAction::ForgetAddress { address } => json!(direct::forget(&address)),
            PlayAction::LeaveServer => self.leave_server()?,
            PlayAction::HoldModsBack { restart } => json!(agree(restart)),
            PlayAction::JoinAnswer(reply) => self.answer_join(reply),
            PlayAction::PlaySinglePlayer { repo } => {
                if !self.settings.saved.developer() {
                    return Err(msg_str!("Turn on Developer mode first.").into());
                }
                let project = self.project(&repo)?;
                self.may_start_game()?;
                if !self.single_player_offered(&project.repo) {
                    return Err(msg_str!(
                        "This build cannot start single player: update it to a newer version."
                    )
                    .into());
                }
                self.settings.saved.selected = Some(project.repo.clone());
                self.start_single_player(project);
                json!({ "next": "started" })
            }
            PlayAction::Play { repo } => {
                let project = self.project(&repo)?;
                self.may_start_game()?;
                // A Vice Mods VI preset while signed out: the sign-in step, not a failed start.
                if self.vicemods_needs_sign_in(&project) {
                    return Ok(Outcome::Value(json!({ "next": "vicemods_signin" })));
                }
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .get(&project_key(&project.repo));
                match PlayPresetPicker::for_project(
                    &project,
                    &self.settings.saved.launch_presets,
                    launch,
                ) {
                    Some(picker) => json!({ "next": "presets", "choice": picker.describe() }),
                    None => self.continue_play(&project),
                }
            }
            PlayAction::ConfirmPreset { repo, index } => {
                let project = self.project(&repo)?;
                self.may_start_game()?;
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .get(&project_key(&project.repo));
                let preset = PlayPresetPicker::for_project(
                    &project,
                    &self.settings.saved.launch_presets,
                    launch,
                )
                .and_then(|picker| index.and_then(|i| picker.options.into_iter().nth(i)));
                let key = project_key(&project.repo);
                let launch = self
                    .settings
                    .saved
                    .project_launch
                    .entry(key.clone())
                    .or_default();
                if let Some(preset) = preset {
                    presets::apply_to_profile(
                        &mut self.settings.saved.launch_presets,
                        launch,
                        &key,
                        preset,
                    )
                    .map_err(|error| msg!("Could not apply the launch preset: {error}"))?;
                }
                launch.preset_choice_confirmed = true;
                self.continue_play(&project)
            }
            PlayAction::StartWithSave { repo, choice } => {
                let project = self.project(&repo)?;
                self.may_start_game()?;
                // Looked at right now: the drive may have been unplugged since the last check.
                self.gamefiles.files_checked = None;
                self.check_files();
                if !self.files_ok() {
                    if self.gamefiles.unplugged {
                        return Err(msg_str!("The drive with your game files is not connected. Plug it in and press Play again.").into());
                    }
                    return Err(msg_str!("Choose the folder with your game files first.").into());
                }
                let choice = match choice {
                    SaveChoice::Continue => saves::LaunchSave::Continue,
                    SaveChoice::Fresh => saves::LaunchSave::Fresh,
                    SaveChoice::Copy { path } => saves::LaunchSave::Copy(PathBuf::from(path)),
                };
                self.start(&ctx, project, Kind::Play(choice));
                Value::Null
            }
            PlayAction::Warm { repo } => {
                let project = self.project(&repo)?;
                self.start(&ctx, project, Kind::Warm);
                Value::Null
            }
            PlayAction::OpenOwnLauncher { repo } => {
                let project = self.project(&repo)?;
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.start(&ctx, project, Kind::OwnLauncher);
                Value::Null
            }
            PlayAction::SetProjectShaders {
                repo,
                before_play,
                pipelines,
            } => {
                let launch = self.launch_mut(&repo);
                launch.prepare_shaders = before_play;
                launch.prepare_pipelines = pipelines;
                self.tidy_launch(&repo);
                Value::Null
            }
            PlayAction::PrepareShaders { repo } => {
                let project = self.project(&repo)?;
                if self
                    .package_features(&project.repo)
                    .is_none_or(|f| !f.prepare_shaders)
                {
                    return Err(msg_str!(
                        "This build cannot prepare its shaders ahead: update it to a newer version."
                    )
                    .to_owned());
                }
                if self.runtime_game_running(&repo) {
                    return Err(msg_str!(
                        "Close the game first: it uses the shaders being prepared."
                    )
                    .to_owned());
                }
                self.start(&ctx, project, Kind::PrepareShaders);
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// Starts `project` as the plain game, without a server.
    pub(super) fn start_single_player(&mut self, project: Project) {
        self.jobs.single_player = true;
        let ctx = self.ctx.clone();
        self.start(&ctx, project, Kind::Play(saves::LaunchSave::Continue));
        // A start refused (another job began meanwhile) leaves nothing behind.
        self.jobs.single_player = false;
    }

    /// Developer mode's "Launch single-player" for `repo`: an installed channel build whose
    /// package starts the plain game (features.json `single_player`).
    pub(crate) fn single_player_offered(&self, repo: &str) -> bool {
        self.settings.saved.developer()
            && self
                .package_features(repo)
                .is_some_and(|features| features.single_player)
    }

    /// After the preset question: a standalone program starts; a game build asks for a save first.
    pub(crate) fn continue_play(&mut self, project: &Project) -> Value {
        let program_args = self
            .settings
            .saved
            .project_launch
            .get(&project_key(&project.repo))
            .and_then(|launch| launch.args.as_deref())
            .map(split_args)
            .unwrap_or_default();
        if !asks_for_save(project, &program_args) {
            let ctx = self.ctx.clone();
            self.start(
                &ctx,
                project.clone(),
                Kind::Play(saves::LaunchSave::Continue),
            );
            json!({ "next": "started" })
        } else {
            json!({ "next": "saves" })
        }
    }

    /// Starts `project` into `server`: Join's last step, for a listed server and one on this PC.
    pub(crate) fn start_join(
        &mut self,
        project: Project,
        server: crate::play::server::OnlineServer,
    ) -> Result<Value, String> {
        if self.settings.saved.needs_telemetry_notice() {
            return Err(NEEDS_TELEMETRY_NOTICE.into());
        }
        self.may_start_game()?;
        self.jobs.join = Some(server);
        self.settings.saved.selected = Some(project.repo.clone());
        let ctx = self.ctx.clone();
        self.start(&ctx, project, Kind::Play(saves::LaunchSave::Continue));
        // A start refused (another job began meanwhile) leaves nothing behind.
        self.jobs.join = None;
        Ok(json!({ "next": "started" }))
    }

    /// Join for the server on this PC: the first of `ports` that answers now, asked again here
    /// rather than trusted from the window.
    pub(crate) fn join_local(
        &mut self,
        ports: &[u16],
        repo: Option<&str>,
    ) -> Result<Value, String> {
        if self.job_running().0 && !self.playing_online() {
            return Err(msg_str!("Wait for the current job to finish.").into());
        }
        let server = crate::online::local::find(ports).ok_or(msg_str!(
            "No ROME VI server is running on this PC right now. Start it, then press Join again."
        ))?;
        self.join_or_switch(repo, local_online(server))
    }

    /// The channel build Join starts: the one asked for, else the one the player is on (see
    /// [`join_channel`]).
    pub(crate) fn join_build(&self, repo: Option<&str>) -> Result<Project, String> {
        if let Some(repo) = repo {
            let project = self.project(repo)?;
            if !project.is_channel() || !project_installed(&project.repo) {
                return Err(msg_str!("Install that build first, on the Builds page.").into());
            }
            return Ok(project);
        }
        let developer = self.settings.saved.developer();
        // Developer mode's own build is one of them, once chosen.
        let installed: Vec<(String, Option<u64>)> = crate::online::channels::listed(developer)
            .into_iter()
            .map(crate::online::channels::repo)
            .chain(self.custom_build().map(|p| p.repo))
            .filter(|repo| project_installed(repo))
            .map(|repo| {
                let ran = crate::app::autoplay::last_run(&repo);
                (repo, ran)
            })
            .collect();
        join_channel(self.settings.saved.selected.as_deref(), &installed).map_or_else(
            || {
                Err(
                    msg_str!("Install ROME VI first: open Builds, pick Release and press Install.")
                        .into(),
                )
            },
            |repo| self.project(&repo),
        )
    }
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum SaveChoice {
    Continue,
    Fresh,
    Copy { path: String },
}

/// Where the game goes for a server on this PC, or one on the home network or at a typed address
/// with its key pinned: by the portal id it names, else its own id and world.
pub(crate) fn local_online(
    server: crate::online::local::LocalServer,
) -> crate::play::server::OnlineServer {
    crate::play::server::OnlineServer {
        address: server.address,
        id: server.id,
        world: server.world,
        name: server.name,
        players: server.players,
        max_players: server.capacity,
        key: server.key,
        punch: None,
        listed: None,
    }
}

/// The channel Join starts when the window names none: the build the player is on. That is the
/// one selected in the library when it is an installed channel; else the channel played last;
/// else the safest one installed (Release first). `installed` are the installed channels, safest
/// first, with when each last ran.
pub(crate) fn join_channel(
    selected: Option<&str>,
    installed: &[(String, Option<u64>)],
) -> Option<String> {
    selected
        .and_then(|repo| installed.iter().find(|(r, _)| r == repo))
        .or_else(|| {
            installed
                .iter()
                .filter(|(_, ran)| ran.is_some())
                .max_by_key(|(_, ran)| *ran)
        })
        .or(installed.first())
        .map(|(repo, _)| repo.clone())
}

#[cfg(test)]
mod join_local_tests {
    use super::*;
    use crate::core::notify::Ctx;
    use crate::settings::Saved;

    #[test]
    fn join_local_refuses_when_no_server_answers() {
        let free = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        let error = app.join_local(&[free], None).unwrap_err();
        assert!(
            error.starts_with("No ROME VI server is running on this PC"),
            "{error}"
        );
        assert!(app.jobs.join.is_none());
    }

    #[test]
    fn a_local_server_has_its_own_world_and_no_portal_id() {
        let key = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";
        let world = crate::online::local::world_of_key(key);
        let server = local_online(crate::online::local::LocalServer {
            id: crate::online::local::local_id(&world),
            address: "127.0.0.1:46060".into(),
            port: 46060,
            name: "Mine".into(),
            mode: "free-roam".into(),
            players: 0,
            capacity: 8,
            page: None,
            world: world.clone(),
            claimed: None,
            key: None,
        });
        assert_eq!(server.address, "127.0.0.1:46060");
        assert_eq!(server.world, world);
        assert_eq!(server.max_players, 8);
        // No telemetry token for it, and Discord neither names it nor lets friends join.
        assert_eq!(server.portal_id(), "");
        assert!(server.listed.is_none());
        // A listed server keeps its portal id.
        let listed = crate::play::server::OnlineServer {
            id: "0193b3f2-7c1a-7d2e-9f00-1234567890ab".into(),
            ..server
        };
        assert_eq!(listed.portal_id(), "0193b3f2-7c1a-7d2e-9f00-1234567890ab");
    }

    #[test]
    fn a_local_server_with_a_portal_id_joins_as_that_server() {
        let id = "0193b3f2-7c1a-7d2e-9f00-1234567890ab";
        let key = "8f3a4c1d2e5b6a7980f1e2d3c4b5a69788f9e0d1c2b3a4958677889900aabbcc";
        let world = crate::online::local::world_of_key(key);
        let server = local_online(crate::online::local::with_page(
            crate::online::local::LocalServer {
                id: crate::online::local::local_id(&world),
                address: "127.0.0.1:46060".into(),
                port: 46060,
                name: "Mine".into(),
                mode: "free-roam".into(),
                players: 1,
                capacity: 8,
                page: None,
                world,
                claimed: Some(id.into()),
                key: None,
            },
            None,
        ));
        // Its saves and telemetry token are the listed server's; the game still goes to this
        // PC, and Discord does not name it.
        assert!(server.listed.is_none());
        assert_eq!(server.portal_id(), id);
        assert_eq!(server.world, crate::online::servers::world_of(id));
        assert_eq!(server.address, "127.0.0.1:46060");
    }
}

#[cfg(test)]
mod join_channel_tests {
    use super::join_channel;

    fn list(items: &[(&str, Option<u64>)]) -> Vec<(String, Option<u64>)> {
        items.iter().map(|(r, t)| (r.to_string(), *t)).collect()
    }

    #[test]
    fn join_uses_the_build_the_player_is_on() {
        let both = list(&[("romevi://release", Some(9)), ("romevi://dev", Some(5))]);
        // Dev picked in the library: Dev, even though Release ran later.
        assert_eq!(
            join_channel(Some("romevi://dev"), &both).as_deref(),
            Some("romevi://dev")
        );
        // Nothing (or not a channel, or one not installed) picked: the one played last.
        let dev_last = list(&[("romevi://release", Some(5)), ("romevi://dev", Some(9))]);
        assert_eq!(
            join_channel(None, &dev_last).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(
            join_channel(Some("owner/custom"), &dev_last).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(
            join_channel(Some("romevi://nightly"), &dev_last).as_deref(),
            Some("romevi://dev")
        );
        // Nothing known: the safest installed, Release first.
        let never = list(&[("romevi://release", None), ("romevi://dev", None)]);
        assert_eq!(
            join_channel(None, &never).as_deref(),
            Some("romevi://release")
        );
        let only_dev = list(&[("romevi://dev", None)]);
        assert_eq!(
            join_channel(None, &only_dev).as_deref(),
            Some("romevi://dev")
        );
        assert_eq!(join_channel(Some("romevi://dev"), &[]), None);
    }
}
