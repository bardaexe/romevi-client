// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! "Configure for my PC": the game settings that suit this PC best, for a build's settings file
//! (runtime/options_file.rs), each with its reason, and the console the game should see.
//!
//! The rules follow what larp's players found (larpcity/larp's `recommend` advice): the game is
//! limited by the processor at about 25 to 30 frames a second on any card, so the choices are
//! about keeping the card's video memory from filling, and built-in frame generation for a
//! smoother picture. Written for ROME VI's launcher; no code of larp's is used.
//!
//! Only options the file has, with a value it offers, are recommended, so a runtime without one
//! of them (larp's own, or an older VODKA) gets the rest.
use crate::integrations::system::Vendor;
use serde::Serialize;

/// The first RTX 40 model number; RTX 40 and 50 cards make DLSS frame generation.
const RTX_40_FIRST: u32 = 4000;
/// The first model number after the RTX 50 cards.
const RTX_50_END: u32 = 6000;
/// The first AMD RX 9000 model number.
const RX_9000_FIRST: u32 = 9000;
/// The first model number after the RX 9000 cards.
const RX_9000_END: u32 = 10000;
/// The first AMD RX model with ray tracing (RX 6000).
const RX_RAY_TRACING_FIRST: u32 = 6000;
/// Video memory (GB) up to which textures go two levels down: a 6 GB card, with room for how
/// the system rounds it.
const VRAM_6_GB: f64 = 6.5;
/// Video memory (GB) up to which textures go one level down and the upscaler is balanced: an
/// 8 GB card.
const VRAM_8_GB: f64 = 8.5;
/// Video memory (GB) up to which the game should see a Series S: a 12 GB card.
const VRAM_12_GB: f64 = 12.5;
/// Logical processors up to which the processor limit is worth a word.
const FEW_THREADS: u32 = 8;
/// Memory (GB) up to which the page file advice is given: 16 GB, with room for rounding.
const RAM_16_GB: f64 = 16.5;

/// What the recommendation goes by.
#[derive(Clone, Debug, Default)]
pub(crate) struct Pc {
    pub vendor: Option<Vendor>,
    /// The main card's name, as the system gives it.
    pub gpu: String,
    pub vram_gb: Option<f64>,
    pub ram_gb: Option<f64>,
    /// Logical processors.
    pub threads: Option<u32>,
}

impl Pc {
    /// The PC as the launcher detected it, with the player's own RAM and video memory, when
    /// they gave them (Settings › Your PC), in place of the detected ones.
    pub(crate) fn of(
        system: Option<&crate::integrations::system::SystemInfo>,
        spec_ram_gb: Option<f64>,
        spec_vram_gb: Option<f64>,
    ) -> Self {
        let gpu = system.and_then(|info| crate::integrations::system::main_gpu(&info.gpus));
        Pc {
            vendor: gpu.map(|card| card.vendor),
            gpu: gpu.map(|card| card.name.clone()).unwrap_or_default(),
            vram_gb: spec_vram_gb.or_else(|| gpu.and_then(|card| card.vram_gb)),
            ram_gb: spec_ram_gb.or_else(|| system.and_then(|info| info.ram_gb)),
            threads: system.and_then(|info| info.cpu_cores),
        }
    }

    fn nvidia(&self) -> bool {
        self.vendor == Some(Vendor::Nvidia)
    }

    /// The number of an RTX, RX or GTX card's model ("RTX 4070 Ti" is 4070).
    fn model(&self, family: &str) -> Option<u32> {
        let upper = self.gpu.to_ascii_uppercase();
        let rest = &upper[upper.find(family)? + family.len()..];
        let digits: String = rest
            .trim_start()
            .chars()
            .take_while(char::is_ascii_digit)
            .collect();
        digits.parse().ok()
    }

    /// An RTX 40 or 50 card: DLSS frame generation of its own.
    fn dlss_frame_generation(&self) -> bool {
        self.nvidia()
            && self
                .model("RTX")
                .is_some_and(|model| (RTX_40_FIRST..RTX_50_END).contains(&model))
    }

    /// An AMD RX 9000 card.
    fn rx_9000(&self) -> bool {
        self.vendor == Some(Vendor::Amd)
            && self
                .model("RX")
                .is_some_and(|model| (RX_9000_FIRST..RX_9000_END).contains(&model))
    }

    /// A card without ray tracing, which the game needs: GTX, or AMD before RX 6000.
    fn no_ray_tracing(&self) -> bool {
        (self.nvidia() && self.model("GTX").is_some())
            || (self.vendor == Some(Vendor::Amd)
                && self
                    .model("RX")
                    .is_some_and(|model| model < RX_RAY_TRACING_FIRST))
    }
}

/// One setting to change.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Change {
    /// The option's key (runtime/options_file.rs `current_key`).
    pub key: String,
    /// What the file has now, and what is recommended.
    pub now: String,
    pub value: String,
    /// Why, in the player's language.
    pub why: String,
}

/// The recommendation for one build.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct Recommendation {
    /// The settings to change; empty when the file already matches.
    pub changes: Vec<Change>,
    /// The console the game should see: true for Series S. None: not known (no card memory).
    pub series_s: Option<bool>,
    pub series_s_why: Option<String>,
    /// What the launcher does not change but the player should know.
    pub advice: Vec<String>,
}

/// The settings that suit `pc`, against the settings file `text`: only options the file offers,
/// and only where its value differs.
pub(crate) fn recommend(pc: &Pc, text: &str) -> Recommendation {
    let mut wanted: Vec<(&str, &str, String)> = Vec::new();
    if let Some(vram) = pc.vram_gb {
        let (detail, why) = if vram <= VRAM_6_GB {
            ("2 levels down", msg_str!("A card with 6 GB or less fills quickly: two levels down keeps the textures in its memory."))
        } else if vram <= VRAM_8_GB {
            ("1 level down", msg_str!("One level down takes about three quarters off the nearest textures' memory, so an 8 GB card does not fill over a long session."))
        } else {
            (
                "full",
                msg_str!("This card has the memory for the textures at full detail."),
            )
        };
        wanted.push(("texture_detail", detail, why.to_owned()));
        let (mode, why) = if vram <= VRAM_8_GB {
            ("balanced", msg_str!("The processor limits the frame rate, so the mode barely changes it: balanced is the sharpest that keeps an 8 GB card's memory free."))
        } else {
            ("quality", msg_str!("The processor limits the frame rate, so the mode barely changes it, and this card has the memory for the sharper picture."))
        };
        wanted.push(("upscaler_mode", mode, why.to_owned()));
    }
    if !pc.no_ray_tracing() {
        wanted.push((
            "frame_generation",
            "2x",
            msg_str!("The game runs at about 25 to 30 frames a second on any card; frame generation shows 50 to 60. Turn it off if you notice input delay.").to_owned(),
        ));
        let (generator, why) = if pc.dlss_frame_generation() {
            (
                "dlss",
                msg_str!("This card makes DLSS frame generation itself."),
            )
        } else {
            ("fsr", msg_str!("FSR frame generation works on any card; this one has no DLSS frame generation of its own."))
        };
        wanted.push(("frame_generator", generator, why.to_owned()));
    }
    if pc.rx_9000() {
        wanted.push((
            "global_illumination_quality",
            "high",
            msg_str!("Global illumination on ultra shows triangle artifacts on cars on RX 9000 cards; high does not.").to_owned(),
        ));
    }
    let changes = wanted
        .into_iter()
        .filter_map(|(key, value, why)| {
            let (_, choices) = crate::runtime::options_file::offered(text, key, false)?;
            if !choices.iter().any(|choice| choice == value) {
                return None;
            }
            let now = crate::runtime::options_file::current(text, key);
            (!now.eq_ignore_ascii_case(value)).then(|| Change {
                key: key.to_owned(),
                now,
                value: value.to_owned(),
                why,
            })
        })
        .collect();
    let (series_s, series_s_why) = match pc.vram_gb {
        Some(vram) if vram <= VRAM_12_GB => (
            Some(true),
            Some(msg_str!("On a card with 12 GB or less, the Series S profile (1080p output, smaller memory pools) keeps card memory free; Series X fills it and the frame rate collapses.").to_owned()),
        ),
        Some(_) => (
            Some(false),
            Some(msg_str!("This card has the memory for the Series X profile and its sharper picture.").to_owned()),
        ),
        None => (None, None),
    };
    let mut advice = Vec::new();
    if pc.vendor.is_some() && !pc.nvidia() {
        advice.push(msg_str!("ROME VI's game client is made for NVIDIA RTX cards; on other cards it may not start.").to_owned());
    }
    if pc.no_ray_tracing() {
        advice.push(
            msg_str!("This card has no ray tracing, which the game needs: it may not start on it.")
                .to_owned(),
        );
    }
    if pc.threads.is_some_and(|threads| threads <= FEW_THREADS) {
        advice.push(msg_str!("The game is limited by the processor: with 8 threads or fewer expect 15 to 25 frames a second whatever the graphics settings.").to_owned());
    }
    if pc.ram_gb.is_some_and(|ram_gb| ram_gb <= RAM_16_GB) {
        advice.push(msg_str!("With 16 GB of memory or less, keep the Windows page file system-managed on an SSD and close browsers and overlays while you play.").to_owned());
    }
    Recommendation {
        changes,
        series_s,
        series_s_why,
        advice,
    }
}

/// `text` with every change of `rec` made.
pub(crate) fn apply(text: &str, rec: &Recommendation) -> String {
    rec.changes.iter().fold(text.to_owned(), |text, change| {
        crate::runtime::options_file::change(&text, &change.key, &change.value, false)
            .unwrap_or(text)
    })
}

/// Whether every option the file offers is still at `default`: nobody has chosen anything yet,
/// so the first start may set it up for this PC.
pub(crate) fn untouched(text: &str) -> bool {
    crate::runtime::options_file::view(Some(text), false, false)
        .options
        .iter()
        .all(|option| {
            option
                .value
                .eq_ignore_ascii_case(crate::runtime::options_file::DEFAULT)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A VODKA settings file, cut short.
    const FILE: &str = "[picture]\r\n\
; Upscaler mode. Render size while DLSS or FSR upscales.\r\n\
; Values: default, native, ultra quality, quality, balanced, performance, ultra performance. Takes effect at once.\r\n\
upscaler_mode = default\r\n\
\r\n\
; Frame generation. Pictures generated between the title's frames.\r\n\
; Values: default, off, 2x, 3x, 4x. Takes effect at once.\r\n\
frame_generation = default\r\n\
\r\n\
; Frame generator. What generates the pictures.\r\n\
; Values: default, dlss, fsr, xess. Takes effect at once.\r\n\
frame_generator = default\r\n\
\r\n\
; Texture detail. Streamed textures coarser.\r\n\
; Values: default, full, 1 level down, 2 levels down. Takes effect at once.\r\n\
texture_detail = default\r\n\
\r\n\
[untested]\r\n\
; Global illumination quality. Quality of the global illumination.\r\n\
; Values: default, low, medium, high, ultra. Takes effect at once.\r\n\
global_illumination_quality = default\r\n";

    fn pc(vendor: Vendor, gpu: &str, vram: f64) -> Pc {
        Pc {
            vendor: Some(vendor),
            gpu: gpu.into(),
            vram_gb: Some(vram),
            ram_gb: Some(32.0),
            threads: Some(16),
        }
    }

    fn keys(rec: &Recommendation) -> Vec<(&str, &str)> {
        rec.changes
            .iter()
            .map(|change| (change.key.as_str(), change.value.as_str()))
            .collect()
    }

    #[test]
    fn an_8_gb_rtx_30_card_saves_memory_and_takes_fsr_frame_generation() {
        let rec = recommend(&pc(Vendor::Nvidia, "NVIDIA GeForce RTX 3070", 8.0), FILE);
        assert_eq!(
            keys(&rec),
            [
                ("texture_detail", "1 level down"),
                ("upscaler_mode", "balanced"),
                ("frame_generation", "2x"),
                ("frame_generator", "fsr"),
            ]
        );
        assert_eq!(rec.series_s, Some(true));
        assert!(rec.advice.is_empty());
        // Applied, the file matches and nothing is left to change.
        let applied = apply(FILE, &rec);
        assert!(applied.contains("\r\ntexture_detail = 1 level down\r\n"));
        assert!(recommend(
            &pc(Vendor::Nvidia, "NVIDIA GeForce RTX 3070", 8.0),
            &applied
        )
        .changes
        .is_empty());
        assert!(untouched(FILE) && !untouched(&applied));
    }

    #[test]
    fn a_16_gb_rtx_40_card_keeps_full_detail_and_series_x() {
        let rec = recommend(&pc(Vendor::Nvidia, "NVIDIA GeForce RTX 4080", 16.0), FILE);
        assert_eq!(
            keys(&rec),
            [
                ("texture_detail", "full"),
                ("upscaler_mode", "quality"),
                ("frame_generation", "2x"),
                ("frame_generator", "dlss"),
            ]
        );
        assert_eq!(rec.series_s, Some(false));
    }

    #[test]
    fn amd_cards_get_their_own_fixes_and_advice() {
        let rec = recommend(&pc(Vendor::Amd, "AMD Radeon RX 9070 XT", 16.0), FILE);
        assert!(keys(&rec).contains(&("global_illumination_quality", "high")));
        assert_eq!(rec.advice.len(), 1, "{:?}", rec.advice);
        // No ray tracing: no frame generation, and the advice says why.
        let old = recommend(&pc(Vendor::Amd, "AMD Radeon RX 5700 XT", 8.0), FILE);
        assert!(!keys(&old)
            .iter()
            .any(|(key, _)| key.starts_with("frame_gen")));
        assert_eq!(old.advice.len(), 2);
    }

    #[test]
    fn only_options_and_values_the_file_has_are_recommended() {
        // larp's own list has no XeSS but has the four options; a file with none of them
        // documented falls back to larp's list.
        let rec = recommend(&pc(Vendor::Nvidia, "RTX 2060", 6.0), "");
        assert!(keys(&rec).contains(&("texture_detail", "2 levels down")));
        // A file that documents only one option gets only that one.
        let one = "[picture]\n; Values: default, off, 2x.\nframe_generation = default\n";
        assert_eq!(
            keys(&recommend(&pc(Vendor::Nvidia, "RTX 2060", 6.0), one)),
            [("frame_generation", "2x")]
        );
        // A PC with little memory and few threads gets advice, not changes.
        let small = Pc {
            ram_gb: Some(16.0),
            threads: Some(8),
            ..pc(Vendor::Nvidia, "RTX 4060", 8.0)
        };
        assert_eq!(recommend(&small, FILE).advice.len(), 2);
        // Without the card's memory, nothing memory-bound is said.
        let unknown = Pc {
            vram_gb: None,
            ..pc(Vendor::Nvidia, "RTX 4060", 8.0)
        };
        let rec = recommend(&unknown, FILE);
        assert_eq!(rec.series_s, None);
        assert!(!keys(&rec).iter().any(|(key, _)| *key == "texture_detail"));
    }
}
