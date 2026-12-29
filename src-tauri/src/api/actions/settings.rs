// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The launcher's own settings: folders, language, privacy and the rest.

use crate::api::actions::known_responsibility;
use crate::api::actions::refuse_while_job;
use crate::api::Outcome;
use crate::app::App;
use crate::core::brand;
use crate::core::dirs::default_workspace;
use crate::core::dirs::set_cache_dir;
use crate::core::dirs::set_saves_dir;
use crate::core::notify::Ctx;
use crate::online::permissions::Permission;
use crate::settings::saved::NOTICE_VERSION;
use crate::settings::saved::TELEMETRY_NOTICE_VERSION;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;
use std::path::PathBuf;

/// The most of the system's languages the launcher keeps, in the order the system gave them.
const SYSTEM_LANGUAGES_MAX: usize = 16;

/// The launcher's own settings: folders, language, privacy and the rest.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum SettingsAction {
    /// Show the warning before an update (false: from now on, not again).
    SetUpdateWarning {
        show: bool,
    },
    /// Let AI agents help with builds (off by default; turning it on needs the "agent-access" warning first).
    SetSaveProtection {
        enabled: bool,
    },
    /// Forgets the player's access to Vice Mods, where the launcher downloads servers' mods for them.
    SignOutViceMods,
    /// Discord shows what the player is doing (discord.rs).
    SetDiscordPresence {
        value: bool,
    },
    /// Discord also shows the server played on, and friends may join it.
    SetDiscordServer {
        value: bool,
    },
    /// The player accepted the notice on what ROME VI records on servers.
    AcceptTelemetryNotice,
    /// Settings › Privacy: whether a server may do `kind` (`what`: which site), from now on
    /// (online/permissions.rs); of `mods` only a no. A game playing there hears it within seconds.
    ChangePermission {
        server: String,
        kind: String,
        #[serde(default)]
        what: Option<String>,
        allow: bool,
    },
    /// Settings › Privacy: what was allowed for this visit only is allowed no more.
    TakePermissionBack {
        server: String,
        kind: String,
        #[serde(default)]
        what: Option<String>,
    },
    /// Settings › Privacy: every answer about a server goes, and its next join asks.
    ForgetServer {
        server: String,
    },
    /// Settings › Privacy: end recording `id` of the player that server `server` makes now.
    EndCapture {
        server: String,
        id: u64,
    },
    /// The player accepted one of the responsibility warnings (only the known ids are kept).
    Acknowledge {
        id: String,
    },
    /// "Get NVIDIA's files": downloads and checks NVIDIA's Streamline files for DLSS (only on the player's press).
    GetNvidiaFiles,
    /// Sets (or clears, with none) the FSR upscaler DLL the title's FidelityFX path uses.
    SetFsrDll {
        path: Option<String>,
    },
    /// Windows builds on a Mac: the runner, and DLSS through MetalFX (runner.rs).
    SetMacRunner {
        runner: crate::play::runner::Choice,
    },
    SetSettings {
        patch: SettingsPatch,
    },
    ChooseInstallDir {
        path: String,
    },
    UseDefaultInstallDir,
    /// Settings: Shader cache folder. Each build keeps its own folder inside.
    ChooseCacheDir {
        path: String,
    },
    UseDefaultCacheDir,
    /// Settings: Saves folder, shared by every build.
    ChooseSavesDir {
        path: String,
    },
    UseDefaultSavesDir,
    /// The answer to "move the installed projects?": "move", "keep" or "cancel".
    ConfirmMove {
        answer: String,
    },
    /// The player agreed to the legal notice.
    AcceptNotice,
    /// The window's language: a tag ("en", or an installed pack's), or none to follow the system.
    SetLanguage {
        language: Option<String>,
    },
    /// Installs the language pack at `path` (language_pack.rs) and shows the window in it.
    ImportLanguage {
        path: String,
    },
    /// Removes an installed language pack; the window follows the system's language again if
    /// it was showing it.
    RemoveLanguage {
        tag: String,
    },
    /// Writes a language pack template to `path`: `window` is the window's English messages.
    ExportLanguageTemplate {
        path: String,
        window: Value,
    },
    /// An installed pack's window messages, for the window to show it.
    LanguageWindow {
        tag: String,
    },
    /// The system's languages in order of preference (the window's `navigator.languages`).
    SetSystemLanguages {
        languages: Vec<String>,
    },
}

impl App {
    pub(super) fn act_settings(
        &mut self,
        action: SettingsAction,
        ctx: Ctx,
    ) -> Result<Outcome, String> {
        let value = match action {
            SettingsAction::SetUpdateWarning { show } => {
                self.settings.saved.skip_update_warning = !show;
                Value::Null
            }
            SettingsAction::SetSaveProtection { enabled } => {
                self.settings.saved.save_protection = enabled;
                Value::Null
            }
            SettingsAction::Acknowledge { id } => {
                let id = known_responsibility(&id).ok_or_else(|| msg!("Unknown warning: {id}"))?;
                if !self.settings.saved.acknowledged.iter().any(|a| a == id) {
                    self.settings.saved.acknowledged.push(id.to_string());
                }
                Value::Null
            }
            SettingsAction::GetNvidiaFiles => {
                crate::play::streamline::start(
                    &self.services.streamline,
                    &ctx,
                    crate::play::streamline::default_dir(),
                );
                Value::Null
            }
            SettingsAction::SetFsrDll { path } => {
                let path = path.map(|p| p.trim().to_string()).filter(|p| !p.is_empty());
                if let Some(path) = &path {
                    let file = std::path::Path::new(path);
                    if !file.is_file() {
                        return Err(msg!("The upscaler DLL {path} is not a file."));
                    }
                    if !file
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("dll"))
                    {
                        return Err(msg_str!("The upscaler must be a .dll file.").into());
                    }
                }
                self.settings.saved.fsr_dll = path;
                Value::Null
            }
            SettingsAction::SetMacRunner { runner } => {
                self.settings.saved.mac_runner = runner;
                crate::play::runner::apply(&self.settings.saved.mac_runner);
                Value::Null
            }
            SettingsAction::SetSettings { patch } => {
                if let Some(value) = patch.proxy_url {
                    let value = value.trim();
                    if !value.is_empty() && !crate::net::proxy::valid(value) {
                        return Err(msg_str!("Enter an HTTP proxy URL with a host and port, such as http://127.0.0.1:7890, without credentials.").into());
                    }
                    self.settings.saved.proxy_url = value.to_string();
                }
                if let Some(value) = patch.warm_before_play {
                    self.settings.saved.warm_before_play = value;
                }
                if let Some(value) = patch.play_on_open {
                    self.settings.saved.play_on_open = value;
                }
                if let Some(value) = patch.warm_pipelines {
                    self.settings.saved.warm_pipelines = value;
                }
                if let Some(value) = patch.ingame_bar {
                    self.settings.saved.ingame_bar = value;
                }
                if let Some(value) = patch.quit_hotkey {
                    let Some(keys) = crate::play::quit_hotkey::Setting::from_text(&value) else {
                        return Err(msg_str!("Those keys can't close the game. Use a function key, or a key with Ctrl or Alt.").into());
                    };
                    self.settings.saved.quit_hotkey = keys;
                    // A game running now follows the new keys.
                    crate::play::quit_hotkey::set_current(keys);
                }
                patch.play.apply(&mut self.settings.saved)?;
                Value::Null
            }
            SettingsAction::ChooseInstallDir { path } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                self.choose_install_dir(PathBuf::from(path).join(brand::FOLDER));
                Value::Null
            }
            SettingsAction::UseDefaultInstallDir => {
                self.choose_install_dir(default_workspace());
                Value::Null
            }
            SettingsAction::ChooseCacheDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.cache_dir = path.trim().to_string();
                set_cache_dir(&self.settings.saved.cache_dir);
                Value::Null
            }
            SettingsAction::UseDefaultCacheDir => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.cache_dir.clear();
                set_cache_dir("");
                Value::Null
            }
            SettingsAction::ChooseSavesDir { path } => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.saves_dir = path.trim().to_string();
                set_saves_dir(&self.settings.saved.saves_dir);
                Value::Null
            }
            SettingsAction::UseDefaultSavesDir => {
                refuse_while_job(self.job_running().0)?;
                self.settings.saved.saves_dir.clear();
                set_saves_dir("");
                Value::Null
            }
            SettingsAction::ConfirmMove { answer } => {
                if self.job_running().0 {
                    return Err(msg_str!("Wait for the current job to finish.").into());
                }
                if let Some((old, new)) = self.settings.pending_move.take() {
                    match answer.as_str() {
                        "move" => {
                            self.apply_install_dir(&new);
                            self.start_move(&ctx, old, new);
                        }
                        "keep" => self.apply_install_dir(&new),
                        _ => {}
                    }
                }
                Value::Null
            }
            SettingsAction::AcceptNotice => {
                self.settings.saved.notice_accepted = NOTICE_VERSION;
                Value::Null
            }
            // Privacy and the window's language, each in a function of its own.
            action => self.act_by_subject(action)?,
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }

    /// The settings actions handled by subject: Settings › Privacy's, else the language's.
    pub(super) fn act_by_subject(&mut self, action: SettingsAction) -> Result<Value, String> {
        if action.is_privacy() {
            self.act_privacy(action)
        } else {
            self.act_language(action)
        }
    }

    /// Settings › Privacy: what the player shares and with whom.
    fn act_privacy(&mut self, action: SettingsAction) -> Result<Value, String> {
        match action {
            SettingsAction::SetDiscordPresence { value } => {
                self.settings.saved.discord_off = !value;
                self.configure_discord();
            }
            SettingsAction::SetDiscordServer { value } => {
                self.settings.saved.discord_server_off = !value;
                self.configure_discord();
            }
            SettingsAction::AcceptTelemetryNotice => {
                self.settings.saved.telemetry_notice_accepted = TELEMETRY_NOTICE_VERSION;
                crate::online::join::set_telemetry_notice(true);
            }
            SettingsAction::ForgetServer { server } => {
                crate::online::permissions::forget(&server);
            }
            SettingsAction::TakePermissionBack { server, kind, what } => {
                if let Some(permission) = Permission::of(&kind, what.as_deref()) {
                    crate::online::permissions::take_back(&server, &permission);
                }
            }
            SettingsAction::ChangePermission {
                server,
                kind,
                what,
                allow,
            } => {
                let what = what.as_deref();
                crate::online::permissions::change(&server, &kind, what, allow)?;
            }
            SettingsAction::SignOutViceMods => {
                crate::online::server_mods::vice_mods::sign_out();
            }
            SettingsAction::EndCapture { server, id } => {
                crate::online::running_captures::end(&server, id);
            }
            // Only the privacy actions come here.
            _ => {}
        }
        Ok(Value::Null)
    }

    /// The window's language: the player's choice, the packs and the system's languages.
    fn act_language(&mut self, action: SettingsAction) -> Result<Value, String> {
        Ok(match action {
            SettingsAction::SetLanguage { language } => {
                if let Some(tag) = &language {
                    let tag = if tag.trim().eq_ignore_ascii_case(crate::core::i18n::ENGLISH) {
                        crate::core::i18n::ENGLISH.to_owned()
                    } else {
                        crate::core::i18n::pack::installed(tag)
                            .ok_or_else(|| msg!("Unknown language: {tag}"))?
                            .tag
                            .clone()
                    };
                    self.settings.saved.language = Some(tag);
                } else {
                    self.settings.saved.language = None;
                }
                self.apply_language();
                Value::Null
            }
            SettingsAction::ImportLanguage { path } => {
                let tag = crate::core::i18n::pack::install(Path::new(&path))?;
                self.settings.saved.language = Some(tag.clone());
                self.apply_language();
                json!(tag)
            }
            SettingsAction::RemoveLanguage { tag } => {
                crate::core::i18n::pack::remove(&tag)?;
                if self
                    .settings
                    .saved
                    .language
                    .as_deref()
                    .is_some_and(|chosen| chosen.eq_ignore_ascii_case(&tag))
                {
                    self.settings.saved.language = None;
                }
                self.apply_language();
                Value::Null
            }
            SettingsAction::ExportLanguageTemplate { path, window } => {
                let mut destination = PathBuf::from(path);
                if destination.extension().is_none() {
                    destination.set_extension("json");
                }
                let file = crate::core::i18n::pack::template(window);
                let bytes = serde_json::to_vec_pretty(&file).expect("a pack serializes");
                std::fs::write(&destination, bytes)
                    .map_err(|error| msg!("Could not save the language template: {error}"))?;
                json!(destination.display().to_string())
            }
            SettingsAction::LanguageWindow { tag } => crate::core::i18n::pack::installed(&tag)
                .ok_or_else(|| msg!("Unknown language: {tag}"))?
                .window
                .clone(),
            SettingsAction::SetSystemLanguages { languages } => {
                self.settings.system_languages =
                    languages.into_iter().take(SYSTEM_LANGUAGES_MAX).collect();
                self.apply_language();
                Value::Null
            }
            // Only the language actions come here.
            _ => Value::Null,
        })
    }

    /// Shows the window in the player's language: their choice, else the system's.
    pub(crate) fn apply_language(&self) {
        crate::core::i18n::set_current(crate::core::i18n::resolve(
            self.settings.saved.language.as_deref(),
            &self.settings.system_languages,
        ));
    }
}

impl SettingsAction {
    /// Settings › Privacy's actions ([`App::act_privacy`]).
    fn is_privacy(&self) -> bool {
        matches!(
            self,
            SettingsAction::SetDiscordPresence { .. }
                | SettingsAction::SetDiscordServer { .. }
                | SettingsAction::AcceptTelemetryNotice
                | SettingsAction::ChangePermission { .. }
                | SettingsAction::TakePermissionBack { .. }
                | SettingsAction::ForgetServer { .. }
                | SettingsAction::EndCapture { .. }
                | SettingsAction::SignOutViceMods
        )
    }
}

/// The most the streamed assets' cache may be set to keep, in GB.
const MAX_ASSET_CACHE_GB: u64 = 1024;

#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct SettingsPatch {
    proxy_url: Option<String>,
    warm_before_play: Option<bool>,
    play_on_open: Option<bool>,
    warm_pipelines: Option<bool>,
    ingame_bar: Option<bool>,
    /// "Alt+F4", "Ctrl+Shift+Q" or "off" (quit_hotkey.rs).
    quit_hotkey: Option<String>,
    #[serde(flatten)]
    pub(super) play: PlayPatch,
}

/// The settings of a patch for Play.
#[derive(Deserialize, Default)]
#[serde(default)]
pub(crate) struct PlayPatch {
    /// Strict handle checks in the sandbox that draws server pages; the next game start uses it.
    pages_strict_handles: Option<bool>,
    /// A server's streamed assets before Play: "ask", "always" or "never".
    server_assets: Option<String>,
    /// The most the streamed assets' cache keeps, in GB.
    asset_cache_gb: Option<u64>,
    launch_args: Option<String>,
    extra_env: Option<String>,
    /// Settings › Voice, whole; a game playing now follows it within a second.
    /// Boxed: the settings are larger than every other action.
    voice: Option<Box<crate::settings::voice::VoiceSettings>>,
    /// What opens the overlay in the game, whole; a game playing now follows it within a second.
    overlay: Option<crate::settings::overlay::OverlaySettings>,
}

impl PlayPatch {
    /// The pages' strict handles, a server's streamed assets, the build's arguments and
    /// environment, the voice settings and the overlay's keys.
    pub(super) fn apply(self, saved: &mut crate::settings::Saved) -> Result<(), String> {
        if let Some(value) = self.pages_strict_handles {
            saved.pages_strict_handles_off = !value;
        }
        if let Some(value) = self.server_assets {
            saved.server_assets = match value.as_str() {
                "always" | "never" => value,
                "ask" => String::new(),
                _ => return Err(msg_str!("Unknown choice for server assets.").into()),
            };
            crate::online::asset_game::set_choice(saved.asset_choice());
        }
        if let Some(value) = self.asset_cache_gb {
            saved.asset_cache_gb = value.clamp(1, MAX_ASSET_CACHE_GB);
        }
        if let Some(value) = self.launch_args {
            saved.launch_args = value;
        }
        if let Some(value) = self.extra_env {
            saved.extra_env = value;
        }
        if let Some(value) = self.voice {
            saved.voice = (*value).checked()?;
            crate::online::join::set_voice(saved.voice.answer(), saved.voice.enabled);
        }
        if let Some(value) = self.overlay {
            saved.overlay = value.checked()?;
            let overlay = &saved.overlay;
            crate::online::overlay::set_keys(overlay.key, &overlay.key_name, overlay.pad_buttons());
            crate::online::overlay::set_compact(overlay.compact);
        }
        Ok(())
    }
}
