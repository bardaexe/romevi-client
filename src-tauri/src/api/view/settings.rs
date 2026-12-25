// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The Settings page's view: the saved settings and what each section shows.

use crate::api::actions::{GPU_FILTER_MAX, LIST_SORT_MAX, LIST_TIER_MAX};
use crate::api::view::DeveloperView;
use crate::app::App;
use crate::core::dirs::cache_root;
use crate::core::dirs::shared_saves;
use crate::core::dirs::workspace;
use crate::core::i18n::localize_opt;
use crate::settings::GraphicsSettings;
use serde::Serialize;

/// A right shift by this many bits turns bytes into MiB.
const BYTES_TO_MIB_SHIFT: u32 = 20;

/// The keyboard-as-controller settings: on or off, and every control with its key.
#[derive(Serialize)]
pub(crate) struct ControllerKeysView {
    on: bool,
    controls: Vec<ControlView>,
}

/// What Discord shows, in the settings' own keys.
#[derive(Serialize)]
pub(crate) struct DiscordView {
    /// Discord shows what the player is doing.
    discord_presence: bool,
    /// It shows the server played on too, and friends may join it.
    discord_server: bool,
}

/// Settings for playing on a server, in the settings' own keys.
#[derive(Serialize)]
pub(crate) struct OnlinePlayView {
    /// Strict handle checks in the sandbox that draws server pages (`ROMEVI_PAGES_STRICT_HANDLES`).
    pages_strict_handles: bool,
    /// A server's streamed assets before Play (online/assets.rs).
    server_assets: ServerAssetsView,
    /// Settings › Voice (settings/voice.rs), and the devices it offers.
    voice: crate::settings::voice::VoiceSettings,
    /// What opens the overlay in the game (settings/overlay.rs).
    overlay: crate::settings::overlay::OverlaySettings,
    audio_devices: crate::platform::AudioDevices,
}

/// A server's streamed assets before Play: "ask" (the player is told their size and confirms),
/// "always" or "never"; the cache keeps at most `cache_gb`. `kept`: the player's kept answers
/// for servers (online/asset_consent.rs), for Settings › Privacy.
#[derive(Serialize)]
pub(crate) struct ServerAssetsView {
    choice: &'static str,
    kept: Vec<crate::online::asset_consent::KeptView>,
    cache_gb: u64,
}

/// The PS4/PS5 controller bridge (pad_bridge.rs).
#[derive(Serialize)]
pub(crate) struct PsPadsView {
    on: bool,
    /// This launcher carries the bridge (Windows).
    available: bool,
}

#[derive(Serialize)]
pub(crate) struct ControlView {
    id: &'static str,
    label: &'static str,
    default_key: u16,
    key: u16,
}

pub(crate) fn controller_keys_view(saved: &crate::settings::Saved) -> ControllerKeysView {
    ControllerKeysView {
        on: saved.controller_keys_on,
        controls: crate::game_settings::controller_keys::CONTROLS
            .iter()
            .map(|control| ControlView {
                id: control.id,
                label: control.label,
                default_key: control.default_key,
                key: crate::game_settings::controller_keys::key_of(
                    &saved.controller_key_bindings,
                    control,
                ),
            })
            .collect(),
    }
}

/// VIctory-NVIDIA's mods folder (mods.rs) and what is in it. None where there is none (off
/// Windows).
#[derive(Serialize)]
pub(crate) struct ModsView {
    folder: String,
    items: Vec<crate::mods::Mod>,
    /// `bindings.ini`, the game's own mouse and keyboard keys, is in the runtime's home.
    bindings: bool,
}

pub(crate) fn mods_view() -> Option<ModsView> {
    let home = crate::mods::victory_home()?;
    let folder = home.join("mods");
    Some(ModsView {
        items: crate::mods::list(&folder),
        folder: folder.display().to_string(),
        bindings: home.join("bindings.ini").is_file(),
    })
}

#[derive(Serialize)]
pub(crate) struct SettingsView {
    proxy_url: String,
    game_dir: String,
    workspace: String,
    install_dir_custom: bool,
    /// Where the shader and pipeline caches are (one folder per build inside).
    cache_dir: String,
    cache_dir_custom: bool,
    /// Where builds play their saves from: the shared folder, or `<workspace>\data` (one per build).
    saves_dir: String,
    saves_shared: bool,
    warm_before_play: bool,
    play_on_open: bool,
    warm_pipelines: bool,
    /// The in-game bar over the game while it plays (ingame_bar.rs).
    ingame_bar: bool,
    /// The keys that close the game from inside it (quit_hotkey.rs): "Alt+F4", or "off".
    quit_hotkey: String,
    /// Strict handle checks for server pages, and a server's streamed assets.
    #[serde(flatten)]
    online: OnlinePlayView,
    launch_args: String,
    extra_env: String,
    graphics: GraphicsSettings,
    /// NVIDIA's Streamline files for DLSS and frame generation (Get NVIDIA's files).
    nvidia: NvidiaView,
    /// The FSR upscaler DLL the player chose, and whether that file is still there.
    fsr_dll: Option<String>,
    fsr_ok: bool,
    /// Windows builds on a Mac (runner.rs); empty elsewhere.
    mac_runner: MacRunnerView,
    gpu_filter: usize,
    show_nuked: bool,
    list_sort: usize,
    include_exact_60_fps: bool,
    /// Sessions go to the portal's benchmark when they end (Settings › Privacy).
    share_sessions: bool,
    list_tier: usize,
    spec_ram_gb: Option<f64>,
    spec_vram_gb: Option<f64>,
    backgrounds_dir: String,
    skip_update_warning: bool,
    save_protection: bool,
    agent_access: bool,
    developer: DeveloperView,
    /// No question when a session ends whether to share it.
    never_ask_share: bool,
    #[serde(flatten)]
    discord: DiscordView,
    /// Whether the player accepted the current notice on what ROME VI records on servers.
    telemetry_notice_accepted: bool,
    controller_keys: ControllerKeysView,
    mods: Option<ModsView>,
    ps_pads: PsPadsView,
    acknowledged: Vec<String>,
    /// Projects (repo) the player said they trust before their first install.
    trusted: Vec<String>,
    /// The player's language choice; none: the system's.
    language: Option<String>,
}

#[derive(Serialize, Default)]
pub(crate) struct MacRunnerView {
    #[serde(flatten)]
    choice: crate::play::runner::Choice,
    /// Why the chosen runner cannot start anything (translated), or none.
    problem: Option<String>,
    /// CrossOver is installed, and its bottles.
    crossover: bool,
    bottles: Vec<String>,
    /// A Wine program found in the usual places, to offer first.
    found_wine: Option<String>,
    /// The chosen Streamline folder has the files DLSS needs.
    streamline_ok: bool,
    /// Linux: the Proton installs found, best first (the first is used unless one is chosen).
    protons: Vec<ProtonView>,
}

#[derive(Serialize)]
pub(crate) struct ProtonView {
    path: String,
    name: String,
}

#[derive(Serialize)]
pub(crate) struct NvidiaView {
    /// A download is running.
    busy: bool,
    /// What the last fetch said (translated), or none.
    status: Option<String>,
    /// NVIDIA's files for DLSS and frame generation are there and checked.
    ready: bool,
    /// Download progress in MB, while busy.
    got_mb: u64,
    total_mb: u64,
    /// The folder the files are kept in.
    dir: String,
}

impl App {
    fn mac_runner_view(&self) -> MacRunnerView {
        if cfg!(target_os = "linux") {
            let choice = self.settings.saved.mac_runner.clone();
            let places = crate::play::runner::Places::here();
            return MacRunnerView {
                problem: localize_opt(
                    crate::play::runner::resolve_linux(&choice, &places)
                        .err()
                        .as_deref(),
                ),
                found_wine: places.wine().map(|wine| wine.display().to_string()),
                protons: places
                    .protons
                    .iter()
                    .map(|install| ProtonView {
                        path: install.path.display().to_string(),
                        name: install.name.clone(),
                    })
                    .collect(),
                choice,
                ..Default::default()
            };
        }
        if !cfg!(target_os = "macos") {
            return MacRunnerView::default();
        }
        let choice = self.settings.saved.mac_runner.clone();
        let streamline = std::path::Path::new(choice.streamline_dir.trim());
        MacRunnerView {
            problem: localize_opt(crate::play::runner::resolve(&choice).err().as_deref()),
            crossover: crate::play::runner::crossover_wine().is_some(),
            bottles: crate::play::runner::bottles(),
            found_wine: crate::play::runner::found_wine().map(|wine| wine.display().to_string()),
            streamline_ok: !choice.streamline_dir.trim().is_empty()
                && crate::play::streamline::present(
                    streamline,
                    &crate::play::streamline::needed(false, true),
                )
                .is_none(),
            choice,
            protons: Vec::new(),
        }
    }

    fn nvidia_view(&self) -> NvidiaView {
        let fetch = self.services.streamline.lock().unwrap().clone();
        let dir = crate::play::streamline::default_dir();
        NvidiaView {
            busy: fetch.busy,
            status: localize_opt(fetch.status.as_deref()),
            ready: crate::play::streamline::missing(
                &dir,
                &crate::play::streamline::needed(true, true),
            )
            .is_none(),
            got_mb: fetch.got >> BYTES_TO_MIB_SHIFT,
            total_mb: fetch.total >> BYTES_TO_MIB_SHIFT,
            dir: dir.display().to_string(),
        }
    }

    /// The Settings page.
    pub(crate) fn settings_view(&self) -> SettingsView {
        SettingsView {
            proxy_url: self.settings.saved.proxy_url.clone(),
            game_dir: self.settings.saved.game_dir.clone(),
            nvidia: self.nvidia_view(),
            fsr_dll: self.settings.saved.fsr_dll.clone(),
            fsr_ok: self
                .settings
                .saved
                .fsr_dll
                .as_ref()
                .is_none_or(|path| std::path::Path::new(path).is_file()),
            mac_runner: self.mac_runner_view(),
            workspace: workspace().display().to_string(),
            install_dir_custom: !self.settings.saved.install_dir.is_empty(),
            cache_dir: cache_root().display().to_string(),
            cache_dir_custom: !self.settings.saved.cache_dir.is_empty(),
            saves_dir: shared_saves()
                .unwrap_or_else(|| workspace().join("data"))
                .display()
                .to_string(),
            saves_shared: !self.settings.saved.saves_dir.is_empty(),
            warm_before_play: self.settings.saved.warm_before_play,
            play_on_open: self.settings.saved.play_on_open,
            ingame_bar: self.settings.saved.ingame_bar,
            quit_hotkey: self.settings.saved.quit_hotkey.to_string(),
            online: OnlinePlayView {
                pages_strict_handles: !self.settings.saved.pages_strict_handles_off,
                server_assets: ServerAssetsView {
                    choice: match self.settings.saved.asset_choice() {
                        crate::online::assets::Choice::Always => "always",
                        crate::online::assets::Choice::Never => "never",
                        crate::online::assets::Choice::Ask => "ask",
                    },
                    kept: crate::online::asset_consent::list(),
                    cache_gb: self.settings.saved.asset_cache_gb(),
                },
                voice: self.settings.saved.voice.clone(),
                overlay: self.settings.saved.overlay.clone(),
                audio_devices: crate::platform::audio_devices(),
            },
            warm_pipelines: self.settings.saved.warm_pipelines,
            launch_args: self.settings.saved.launch_args.clone(),
            extra_env: self.settings.saved.extra_env.clone(),
            graphics: self.settings.saved.default_graphics(),
            gpu_filter: self.settings.saved.gpu_filter.min(GPU_FILTER_MAX),
            show_nuked: self.settings.saved.show_nuked,
            list_sort: self.settings.saved.list_sort.min(LIST_SORT_MAX),
            include_exact_60_fps: self.settings.saved.include_exact_60_fps,
            share_sessions: self.settings.saved.sharing_sessions(),
            list_tier: self.settings.saved.list_tier.min(LIST_TIER_MAX),
            spec_ram_gb: self.settings.saved.spec_ram_gb,
            spec_vram_gb: self.settings.saved.spec_vram_gb,
            backgrounds_dir: crate::settings::backgrounds::folder().display().to_string(),
            skip_update_warning: self.settings.saved.skip_update_warning,
            save_protection: self.settings.saved.save_protection,
            agent_access: self.settings.saved.agent_access,
            developer: self.developer_view(),
            never_ask_share: self.settings.saved.never_ask_share,
            discord: DiscordView {
                discord_presence: !self.settings.saved.discord_off,
                discord_server: !self.settings.saved.discord_server_off,
            },
            telemetry_notice_accepted: self.settings.saved.telemetry_notice_current(),
            controller_keys: controller_keys_view(&self.settings.saved),
            mods: mods_view(),
            ps_pads: PsPadsView {
                on: self.settings.saved.ps_pads_on,
                available: crate::play::pad_bridge::available(),
            },
            acknowledged: self.settings.saved.acknowledged.clone(),
            trusted: self.settings.saved.trusted.clone(),
            language: self.settings.saved.language.clone(),
        }
    }
}
