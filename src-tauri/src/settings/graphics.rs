// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The graphics settings a project starts with: the launcher's defaults and each project's own
//! (GraphicsSettings), the memory saver and the output resolution.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub(crate) struct GraphicsSettings {
    pub(crate) series_s: bool,
    pub(crate) render_scale: f32,
    pub(crate) fix_8gb: bool,
    pub(crate) bright_shadows: bool,
    pub(crate) fullscreen: bool,
    #[serde(default)]
    pub(crate) output: OutputResolution,
    #[serde(default)]
    pub(crate) memory: MemorySaver,
    /// A launch profile's options (launch_profile.rs): larp's frame rate, stream budget and
    /// intro videos. Other builds ignore them.
    #[serde(default)]
    pub(crate) runtime: crate::play::profile::Options,
}

/// How hard the game is asked to give memory back (after VIctory-LITE's low-memory launcher by
/// vix0e0e, GPL-3.0, as KLBF Lab's "Memory Light" carries it). Each switch is set under both names
/// a fork may read it by: `VICTORY_` (VIctory-LITE and the forks with its code) and `KLBF_`
/// (KLBF Lab's port). A fork without them ignores them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub(crate) enum MemorySaver {
    #[default]
    Normal,
    /// For 16 GB of RAM: idle memory given back sooner. Mostly against out-of-memory crashes.
    Light,
    /// For 8 GB of video memory too: also fewer slots and smaller texture uploads, and textures
    /// capped at 512 pixels (a softer picture).
    VeryLight,
}

impl MemorySaver {
    /// The switches, without a prefix ([`Self::lines`] adds both).
    fn switches(self) -> &'static [(&'static str, &'static str)] {
        // LITE's POOL_BLOCK_MB=4 is left out: KLBF Lab found Light crashing with it at the first
        // uploads on an RX 9070 XT.
        const LIGHT: &[(&str, &str)] = &[
            ("LIBRARY_IDLE_MS", "15000"),
            ("SNAPSHOT_POOL_MB", "128"),
            ("EXACT_TRIM", "1"),
            ("DSTORAGE_RAM_ACCOUNTING", "1"),
            ("SCRATCH_SPARE_MB", "32"),
            ("POOL_IDLE_BLOCKS", "2"),
            ("STAGING_SPARES", "2"),
            ("STAGING_PACK", "1"),
            ("TILE_IDLE_RELEASE", "1"),
            ("WINDOW_IDLE_MS", "2500"),
            ("SEND_SPARE_MB", "32"),
        ];
        const VERY_LIGHT: &[(&str, &str)] = &[
            ("LIBRARY_IDLE_MS", "15000"),
            ("SNAPSHOT_POOL_MB", "128"),
            ("EXACT_TRIM", "1"),
            ("DSTORAGE_RAM_ACCOUNTING", "1"),
            ("SCRATCH_SPARE_MB", "32"),
            ("POOL_IDLE_BLOCKS", "2"),
            ("STAGING_SPARES", "2"),
            ("STAGING_PACK", "1"),
            ("TILE_IDLE_RELEASE", "1"),
            ("WINDOW_IDLE_MS", "1500"),
            ("SEND_SPARE_MB", "16"),
            ("DYNAMIC_SLOTS", "262144"),
            ("TEXTURE_STAGE_MB", "64"),
            ("CARD_BUFFERS_MB", "128"),
            ("TEXTURE_MAX_DIM", "512"),
            ("TEXTURE_MAX_DIM_AUX", "256"),
            ("TEXTURE_PRESSURE_CAP", "1"),
            // The title buffers kept on the card (about 630 MB on an 8 GB card by default) stay in
            // the PC's memory instead: shaders read them over the bus, the card keeps the room.
            ("CARD_WINDOWS_MB", "0"),
        ];
        match self {
            Self::Normal => &[],
            Self::Light => LIGHT,
            Self::VeryLight => VERY_LIGHT,
        }
    }

    /// The switches as Launch options lines, each under both prefixes.
    pub(crate) fn lines(self) -> String {
        self.switches()
            .iter()
            .flat_map(|(name, value)| {
                crate::play::script_preset::SWITCH_PREFIXES
                    .iter()
                    .map(move |prefix| format!("\n{prefix}{name}={value}"))
            })
            .collect()
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum OutputResolution {
    #[default]
    Default,
    P720,
    P936,
    P1080,
    P1440,
    P2160,
    /// 16:9 at the main display's height, no wider than it: the whole height used, no stretching
    /// (5120x1440 gives 2560x1440). 1920x1080 when the display is not known.
    Screen,
}

impl OutputResolution {
    pub(crate) fn dimensions(self) -> Option<String> {
        match self {
            Self::Default => None,
            Self::P720 => Some("1280x720".into()),
            Self::P936 => Some("1664x936".into()),
            Self::P1080 => Some("1920x1080".into()),
            Self::P1440 => Some("2560x1440".into()),
            Self::P2160 => Some("3840x2160".into()),
            Self::Screen => {
                let (width, height) = screen_16_9(crate::platform::primary_screen());
                Some(format!("{width}x{height}"))
            }
        }
    }

    /// The output's height in pixels, `None` for the game's own.
    pub(crate) fn height(self) -> Option<u32> {
        let size = self.dimensions()?;
        size.split_once('x')?.1.parse().ok()
    }
}

/// The size [`screen_16_9`] gives when the screen is not known, in pixels.
const NO_SCREEN_SIZE: (u32, u32) = (1920, 1080);

/// The width part of the 16:9 aspect ratio.
const ASPECT_WIDTH: f64 = 16.0;

/// The height part of the 16:9 aspect ratio.
const ASPECT_HEIGHT: f64 = 9.0;

/// A 16:9 size at the screen's height, no wider than the screen (KLBF Lab's choice for its
/// presets): 2560x1080 gives 1920x1080, 1920x1200 gives 1920x1080. No screen: 1920x1080.
pub(crate) fn screen_16_9(screen: Option<(u32, u32)>) -> (u32, u32) {
    let Some((width, height)) = screen.filter(|(w, h)| *w > 0 && *h > 0) else {
        return NO_SCREEN_SIZE;
    };
    let mut out = (
        (height as f64 * ASPECT_WIDTH / ASPECT_HEIGHT).round() as u32,
        height,
    );
    if out.0 > width {
        out = (
            width,
            (width as f64 * ASPECT_HEIGHT / ASPECT_WIDTH).round() as u32,
        );
    }
    // Even sizes: some upscalers refuse odd ones.
    (out.0 & !1, out.1 & !1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::ProjectLaunch;
    use crate::settings::Saved;

    #[test]
    fn screen_output_fits_the_screen_height_at_16_9() {
        assert_eq!(screen_16_9(Some((1920, 1080))), (1920, 1080));
        assert_eq!(screen_16_9(Some((5120, 1440))), (2560, 1440));
        assert_eq!(screen_16_9(Some((3440, 1440))), (2560, 1440));
        assert_eq!(screen_16_9(Some((1920, 1200))), (1920, 1080));
        assert_eq!(screen_16_9(Some((1366, 768))), (1364, 768));
        assert_eq!(screen_16_9(None), (1920, 1080));
    }

    #[test]
    fn the_memory_saver_sets_each_switch_under_both_names() {
        assert!(MemorySaver::Normal.lines().is_empty());
        let light = MemorySaver::Light.lines();
        assert!(light.contains("\nVICTORY_EXACT_TRIM=1") && light.contains("\nKLBF_EXACT_TRIM=1"));
        assert!(!light.contains("POOL_BLOCK_MB"));
        assert!(!light.contains("TEXTURE_MAX_DIM"));
        let very = MemorySaver::VeryLight.lines();
        assert!(
            very.contains("\nVICTORY_TEXTURE_MAX_DIM=512")
                && very.contains("\nKLBF_WINDOW_IDLE_MS=1500")
        );
        assert!(MemorySaver::Light < MemorySaver::VeryLight);
    }

    #[test]
    fn default_graphics_round_trip_and_respect_project_overrides() {
        // Settings written by older versions have no output field.
        let mut saved: Saved = serde_json::from_str(r#"{"fullscreen":true}"#).unwrap();
        assert_eq!(saved.default_graphics().output, OutputResolution::Default);
        assert!(saved.default_graphics().fullscreen);
        let mut graphics = saved.default_graphics();
        graphics.series_s = true;
        graphics.render_scale = 0.75;
        graphics.fix_8gb = true;
        graphics.bright_shadows = true;
        graphics.fullscreen = false;

        let mut local = graphics;
        local.output = OutputResolution::P720;
        saved.project_launch.insert(
            "owner/custom".into(),
            ProjectLaunch {
                graphics: Some(local),
                ..ProjectLaunch::default()
            },
        );

        for output in [
            OutputResolution::P720,
            OutputResolution::P936,
            OutputResolution::P1080,
            OutputResolution::P1440,
            OutputResolution::P2160,
            OutputResolution::Default,
        ] {
            graphics.output = output;
            saved.set_default_graphics(graphics);
            assert!(saved.default_graphics() == graphics);
            let json = serde_json::to_string(&saved).unwrap();
            saved = serde_json::from_str(&json).unwrap();
            assert!(saved.default_graphics() == graphics);
            assert!(saved.graphics_for("owner/inherited") == graphics);
            assert!(saved.graphics_for("Owner/Custom") == local);
        }

        saved
            .project_launch
            .get_mut("owner/custom")
            .unwrap()
            .graphics = None;
        assert!(saved.graphics_for("owner/custom") == graphics);
    }
}
