// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a runtime's own output says ([`LogWords`]), and reading a line whichever runtime wrote it.

/// The most hexadecimal digits in a crash offset (a 64-bit number).
const CRASH_OFFSET_HEX_DIGITS: usize = 16;

/// The words a runtime writes its log in.
#[derive(Debug)]
pub(crate) struct LogWords {
    /// The renderer's part of a line that gives the frame rate.
    pub frame_rate: &'static str,
    /// The start of the line that says the game stopped, before where.
    pub crashed: &'static str,
    /// What the title's mapped copy is named by; its hash and `.dll` follow.
    pub title_image: &'static str,
    /// What every line of a stall sample's head starts with.
    pub stalled: &'static str,
    /// What the summary line of a stall sample starts with.
    pub stall_frames: &'static str,
}

impl LogWords {
    /// The offset in the title's image that a line names, lower case without leading zeros.
    pub(super) fn crash_offset(&self, line: &str) -> Option<String> {
        let (_, rest) = line.split_once(self.title_image)?;
        let (_, rest) = rest.split_once("+0x")?;
        let hex: String = rest.chars().take_while(char::is_ascii_hexdigit).collect();
        let hex = hex.trim_start_matches('0').to_ascii_lowercase();
        (!hex.is_empty() && hex.len() <= CRASH_OFFSET_HEX_DIGITS).then_some(hex)
    }
}

/// The log words of every runtime described here.
const ALL: &[&LogWords] = &[&super::larp::LOG];

/// The offset in the title's image where a line says the game stopped.
pub(crate) fn crash_offset(line: &str) -> Option<String> {
    ALL.iter().find_map(|words| words.crash_offset(line))
}

/// What follows the head of a stall sample in `line`.
pub(crate) fn after_stalled(line: &str) -> Option<&str> {
    ALL.iter()
        .find_map(|words| Some(line.split_once(words.stalled)?.1))
}

/// The frames a stall sample's summary line lists.
pub(crate) fn after_stall_frames(line: &str) -> Option<&str> {
    ALL.iter()
        .find_map(|words| Some(line.split_once(words.stall_frames)?.1))
}

/// Whether a line is the renderer's own.
pub(crate) fn is_frame_rate(line: &str) -> bool {
    ALL.iter().any(|words| line.contains(words.frame_rate))
}
