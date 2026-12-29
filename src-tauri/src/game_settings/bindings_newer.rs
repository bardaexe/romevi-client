// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The controls and options of `bindings.ini` (bindings.rs) that only newer runtimes read. An older
//! one passes over them, so its build does not show them.

use super::bindings::{many, one, opt, BindingOption, Control, OptionKind, DEFAULT_TEXT};
use crate::runtime::options_file::{documented, Section};

/// The controls newer runtimes added, in their order.
pub(crate) const NEWER_CONTROLS: &[Control] = &[
    many("Horn", &["N"]),
    one("AircraftPitchForward", &["AircraftPitchDown"], &["Shift"]),
    one("AircraftPitchBack", &["AircraftPitchUp"], &["Ctrl"]),
    one("AircraftRollLeft", &[], &[]),
    one("AircraftRollRight", &[], &[]),
    one("AircraftFire", &[], &[]),
    one("AircraftGear", &["aircraft_gear", "LandingGear"], &["G"]),
];

/// The time the accelerator key takes to full gas, in milliseconds, as the runtime's own menu
/// offered it; 0 is at once.
const GAS_STEPS: &[f64] = &[0.0, 300.0, 500.0, 700.0, 1000.0, 1500.0];

/// The options newer runtimes added.
pub(crate) const NEWER_OPTIONS: &[BindingOption] = &[
    opt(
        "AutoPadLayout",
        &["auto_pad_layout"],
        OptionKind::Switch(true),
    ),
    opt(
        "GasRiseMs",
        &["gas_rise_ms"],
        OptionKind::Steps(GAS_STEPS, 0, 0.0),
    ),
    opt("AircraftBumperYaw", &[], OptionKind::Switch(false)),
    opt("AircraftTenkeyless", &[], OptionKind::Switch(false)),
];

/// The lines a newer runtime's own default file has beside [`DEFAULT_TEXT`]'s.
const NEWER_DEFAULT_TEXT: &str = "\
AutoPadLayout = 1
GasRiseMs = 0
AircraftTenkeyless = 0
Horn = N
AircraftPitchForward = Shift
AircraftPitchBack = Ctrl
AircraftGear = G
";

/// Whether a build's runtime is a newer one: its settings file (`settings`) documents the
/// controller's options, which came with them.
pub(crate) fn is_newer(settings: &str) -> bool {
    documented(settings)
        .iter()
        .any(|option| option.section == Section::Controller)
}

/// The runtime's default file, for a build that has none yet and for Reset to defaults.
pub(crate) fn default_text(newer: bool) -> String {
    if newer {
        format!("{DEFAULT_TEXT}{NEWER_DEFAULT_TEXT}")
    } else {
        DEFAULT_TEXT.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::super::bindings::{keys, option_value, set_keys, set_option};
    use super::super::bindings_view::view;
    use super::*;

    #[test]
    fn only_a_newer_build_shows_the_newer_controls() {
        assert!(!is_newer(
            "[picture]\n; Gamma. x.\n; Values: default, 1.\ngamma = default\n"
        ));
        assert!(is_newer(
            "[controller]\n; Speaker. x.\n; Values: default, off.\ncontroller_speaker = default\n"
        ));
        let has = |newer: bool| {
            let shown = view(None, false, true, newer);
            (
                shown.controls.iter().any(|control| control.key == "Horn"),
                shown.options.iter().any(|option| option.key == "GasRiseMs"),
            )
        };
        assert_eq!(has(false), (false, false));
        assert_eq!(has(true), (true, true));
    }

    #[test]
    fn the_newer_defaults_and_changes_read_as_the_runtime_reads_them() {
        let text = default_text(true);
        for control in NEWER_CONTROLS {
            assert_eq!(
                keys(&text, control).unwrap_or_default(),
                control.default,
                "{}",
                control.key
            );
        }
        let gas = &NEWER_OPTIONS[1];
        assert_eq!(option_value(&text, gas), "0");
        let changed = set_option(&text, "GasRiseMs", "700").unwrap();
        assert_eq!(option_value(&changed, gas), "700");
        let off = set_option(&changed, "GasRiseMs", "0").unwrap();
        assert_eq!(off, text);
        let horn = set_keys(&text, "Horn", &["B".into()]).unwrap();
        assert!(horn.contains("\nHorn = B\n"));
    }
}
