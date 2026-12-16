// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Mods, ReShade and Vice Mods.

use crate::api::actions::open_folder;
use crate::api::actions::NO_MODS;
use crate::api::Outcome;
use crate::app::App;
use crate::core::dirs::workspace;
use crate::core::notify::Ctx;
use serde::Deserialize;
use serde_json::{json, Value};
use std::path::Path;

/// Mods, ReShade and Vice Mods.
#[derive(Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub(crate) enum ModsAction {
    /// Copies a DLL into VIctory-NVIDIA's mods folder (mods.rs), on.
    ModAdd {
        path: String,
    },
    /// Turns a mod in the mods folder on or off, by its name there (`x.dll` or `x.dll.off`).
    ModSetOn {
        entry: String,
        on: bool,
    },
    /// Deletes a mod from the mods folder, by its name there.
    ModRemove {
        entry: String,
    },
    /// ReShade (reshade.rs): looks up reshade.me's newest version and ReShade's package list,
    /// once a start, or again when `again`.
    ReshadeCheck {
        #[serde(default)]
        again: bool,
    },
    /// Installs ReShade beside a larp build's program, or updates it to the newest.
    ReshadeInstall {
        repo: String,
    },
    ReshadeSetOn {
        repo: String,
        on: bool,
    },
    /// Takes out every file the launcher put there for ReShade.
    ReshadeRemove {
        repo: String,
    },
    ReshadePackage {
        repo: String,
        name: String,
        on: bool,
    },
    ReshadeLook {
        repo: String,
        look: String,
    },
    /// The Mods tab (vice_mods.rs): Vice Mods VI installed or not, the setup offered, where the
    /// player stands with it, and the installed builds with their presets. The release list is
    /// asked for again when `refresh`.
    ViceMods {
        #[serde(default)]
        refresh: bool,
    },
    /// Downloads Vice Mods VI's setup from its own host, checks its SHA-256 and starts it. The
    /// player agreed in the window first.
    ViceModsInstall,
    /// Opens Vice Mods VI.
    ViceModsOpen,
    /// Sends a `vicemods://` link (vicemods_bridge.rs `Link`): detection, a preset, a new preset.
    ViceModsSend {
        link: crate::mods::vicemods_bridge::Link,
    },
    /// The Vice Mods VI preset `repo` plays with; None plays clean.
    ViceModsPreset {
        repo: String,
        #[serde(default)]
        preset: Option<String>,
    },
    /// Opens the folder Vice Mods VI deploys `repo`'s mods into (vicemods_bridge.rs `ModsFolder`).
    ViceModsFolder {
        repo: String,
    },
}

impl App {
    pub(super) fn act_mods(&mut self, action: ModsAction, ctx: Ctx) -> Result<Outcome, String> {
        let value = match action {
            ModsAction::ModAdd { path } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                json!(crate::mods::add(&folder, Path::new(&path))?)
            }
            ModsAction::ModSetOn { entry, on } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::set_on(&folder, &entry, on)?;
                Value::Null
            }
            ModsAction::ModRemove { entry } => {
                let folder = crate::mods::folder().ok_or(NO_MODS)?;
                crate::mods::remove(&folder, &entry)?;
                Value::Null
            }
            ModsAction::ReshadeCheck { again } => {
                self.reshade_check(again);
                Value::Null
            }
            ModsAction::ReshadeInstall { repo } => {
                self.reshade_install(&repo)?;
                Value::Null
            }
            ModsAction::ReshadeSetOn { repo, on } => {
                self.reshade_set_on(&repo, on)?;
                Value::Null
            }
            ModsAction::ReshadeRemove { repo } => {
                self.reshade_remove(&repo)?;
                Value::Null
            }
            ModsAction::ReshadePackage { repo, name, on } => {
                self.reshade_set_package(&repo, &name, on)?;
                Value::Null
            }
            ModsAction::ReshadeLook { repo, look } => {
                self.reshade_set_look(&repo, &look)?;
                Value::Null
            }
            ModsAction::ViceMods { refresh } => {
                let ctx = self.ctx.clone();
                let status = crate::mods::vicemods_status::cached();
                let builds = self.vicemods_build_views(status.as_deref());
                let view =
                    crate::mods::vice_mods::view(refresh, builds, status.as_deref(), move || {
                        ctx.request_repaint()
                    });
                serde_json::to_value(view).map_err(|error| error.to_string())?
            }
            ModsAction::ViceModsInstall => {
                let ctx = self.ctx.clone();
                crate::mods::vice_mods::install(
                    &workspace().join("downloads").join("vice-mods"),
                    move || ctx.request_repaint(),
                )?;
                Value::Null
            }
            ModsAction::ViceModsOpen => {
                crate::mods::vice_mods::open_app()?;
                Value::Null
            }
            ModsAction::ViceModsSend { link } => {
                self.send_vicemods_link(&link)?;
                Value::Null
            }
            ModsAction::ViceModsPreset { repo, preset } => {
                self.set_vicemods_preset(&repo, preset)?;
                Value::Null
            }
            ModsAction::ViceModsFolder { repo } => {
                let path = self.vicemods_folder(&repo)?;
                open_folder(&path)?;
                Value::Null
            }
        };
        ctx.request_repaint();
        Ok(Outcome::Value(value))
    }
}
