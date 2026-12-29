// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A build's mouse and keyboard controls (bindings.rs) as the window shows them.

use super::bindings::{keys, option_value, BindingOption, Control, OptionKind, CONTROLS, OPTIONS};
use super::bindings_newer::{default_text, NEWER_CONTROLS, NEWER_OPTIONS};
use serde::Serialize;

/// One control as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct ControlView {
    pub key: &'static str,
    pub keys: Vec<String>,
    pub default: Vec<&'static str>,
    pub single: bool,
}

impl ControlView {
    fn of(control: &Control, text: &str) -> Self {
        let defaults = || {
            control
                .default
                .iter()
                .map(|key| (*key).to_owned())
                .collect()
        };
        ControlView {
            key: control.key,
            keys: keys(text, control).unwrap_or_else(defaults),
            default: control.default.to_vec(),
            single: control.single,
        }
    }
}

/// One option as the window shows it.
#[derive(Debug, Serialize, PartialEq)]
pub(crate) struct OptionView {
    pub key: &'static str,
    /// The words offered (empty for a switch or a number).
    pub choices: Vec<&'static str>,
    /// A sensitivity's steps.
    pub steps: Vec<f64>,
    pub value: String,
}

impl OptionView {
    fn of(option: &BindingOption, text: &str) -> Self {
        let (choices, steps) = match option.kind {
            OptionKind::Word(words) => (words.to_vec(), Vec::new()),
            OptionKind::Steps(steps, ..) => (Vec::new(), steps.to_vec()),
            OptionKind::Switch(_) => (Vec::new(), Vec::new()),
        };
        OptionView {
            key: option.key,
            choices,
            steps,
            value: option_value(text, option),
        }
    }
}

/// The controls as the window shows them.
#[derive(Debug, Serialize)]
pub(crate) struct View {
    /// Whether the file exists (the runtime writes it at the first start; until then the
    /// defaults show, and a change writes the default file with it).
    pub exists: bool,
    /// Whether the build's game runs.
    pub running: bool,
    /// Whether its runtime applies a change while it runs.
    pub live: bool,
    pub options: Vec<OptionView>,
    pub controls: Vec<ControlView>,
}

/// The view of a file (None: none yet, the defaults show). `newer`: the build's runtime reads
/// the newer controls too (bindings_newer.rs).
pub(crate) fn view(text: Option<&str>, running: bool, live: bool, newer: bool) -> View {
    let defaults = default_text(newer);
    let shown = text.unwrap_or(&defaults);
    let (more_options, more_controls) = if newer {
        (NEWER_OPTIONS, NEWER_CONTROLS)
    } else {
        (&[][..], &[][..])
    };
    View {
        exists: text.is_some(),
        running,
        live,
        options: OPTIONS
            .iter()
            .chain(more_options)
            .map(|option| OptionView::of(option, shown))
            .collect(),
        controls: CONTROLS
            .iter()
            .chain(more_controls)
            .map(|control| ControlView::of(control, shown))
            .collect(),
    }
}
