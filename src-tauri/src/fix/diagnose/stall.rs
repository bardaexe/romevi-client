// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The game client's stall samples (`larp-loader` `stall.rs`): when the game made no progress
//! for 10 s and again for 25 s, its crash log gets `larp: stall N s without progress`, then
//! `larp: stall frames: <frame> (<n> threads), ...` (the game's own code each thread group stood
//! in), then every thread's stack. A stall written before the watchdog's stop (`2215c35`) says
//! the game stopped responding, and where.

use crate::fix::diagnose::larp_crash_offset;
use crate::fix::diagnose::Finding;

/// The id of the stall finding, for the community benchmark (telemetry.rs).
pub(crate) const LOG_LARP_STALL: &str = "log-larp-stall";

/// Where the title's watchdog stops the game after 30 s without progress.
pub(crate) const WATCHDOG_OFFSET: &str = "2215c35";

/// What every line of a stall sample's head starts with.
const STALL_TOKEN: &str = "larp: stall ";

/// The head of a stall sample after its seconds.
const STALL_HEAD_END: &str = " s without progress";

/// What the summary line of a stall sample starts with.
const FRAMES_TOKEN: &str = "larp: stall frames: ";

/// The most frames named in the finding.
const FRAMES_SHOWN: usize = 4;

/// Whether `line` is a stall sample's head or summary line: kept when a crash log is cut
/// short (`dev::harness::crash_growth`).
pub(crate) fn is_stall_line(line: &str) -> bool {
    line.contains(STALL_TOKEN)
}

/// The seconds in a stall sample's head (`larp: stall 25 s without progress (...)`).
fn stall_seconds(line: &str) -> Option<u64> {
    let (_, rest) = line.split_once(STALL_TOKEN)?;
    let (seconds, _) = rest.split_once(STALL_HEAD_END)?;
    seconds.trim().parse().ok()
}

/// The frames of a stall sample's summary line, each as its offset in the game's code and the
/// threads in it (`2215b10 (12 threads)`). A frame cut short at the line's end is left out.
fn stall_frames(line: &str) -> Option<Vec<String>> {
    let (_, rest) = line.split_once(FRAMES_TOKEN)?;
    Some(
        rest.split(", ")
            .filter_map(|entry| {
                let offset = larp_crash_offset(entry)?;
                let (_, threads) = entry.split_once(" (")?;
                let threads = threads.strip_suffix(')')?;
                Some(format!("{offset} ({threads})"))
            })
            .take(FRAMES_SHOWN)
            .collect(),
    )
}

/// A stall sample written before the watchdog stopped the game.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Stall {
    /// How long the game had made no progress at the last sample.
    pub(crate) seconds: u64,
    /// Where its threads stood in its own code (none named: not known).
    pub(crate) frames: Vec<String>,
}

/// The last stall sample before the first watchdog stop in `lines`; None without a stop at
/// [`WATCHDOG_OFFSET`], or without a sample before it.
pub(crate) fn stall_before_watchdog<S: AsRef<str>>(lines: &[S]) -> Option<Stall> {
    let stop = lines.iter().position(|line| {
        let line = line.as_ref();
        !is_stall_line(line) && larp_crash_offset(line).as_deref() == Some(WATCHDOG_OFFSET)
    })?;
    let before = &lines[..stop];
    let head = before
        .iter()
        .rposition(|line| stall_seconds(line.as_ref()).is_some())?;
    let seconds = stall_seconds(before[head].as_ref())?;
    let frames = before[head..]
        .iter()
        .find_map(|line| stall_frames(line.as_ref()))
        .unwrap_or_default();
    Some(Stall { seconds, frames })
}

impl Stall {
    /// What the player is told.
    pub(crate) fn finding(&self) -> Finding {
        let seconds = self.seconds;
        let detail = if self.frames.is_empty() {
            msg!("It made no progress for {seconds} s and more, and its watchdog closed it. The game's crash log has every thread's stack from that moment. Play again; if it stops again, send the report from Fix and verify: it has the crash log.")
        } else {
            let frames = self.frames.join(", ");
            msg!("It made no progress for {seconds} s and more, and its watchdog closed it. It stood in the game's code at {frames}. Play again; if it stops again at the same place, send the report from Fix and verify: it has the crash log.")
        };
        Finding {
            title: msg_str!("The game stopped responding.").to_string(),
            detail,
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HEAD: &str = "larp: stall 25 s without progress (87 threads, 31 different stacks)";
    const FRAMES: &str = "larp: stall frames: larp-image-b99f876b74d4a77f.dll+0x2215b10 (12 threads), larp-image-b99f876b74d4a77f.dll+0x10 (1 thread)";
    const STOP: &str = "larp: unhandled exception 0xc0000005 at larp-image-b99f876b74d4a77f.dll+0x2215c35 (write 0x0: nothing there)";

    #[test]
    fn a_stall_before_the_watchdog_names_where_the_game_stood() {
        let lines = [
            "larp: stall 10 s without progress (87 threads, 30 different stacks)",
            "larp: stall frames: larp-image-b99f876b74d4a77f.dll+0x1 (2 threads)",
            "  2 threads: 1, 2",
            HEAD,
            FRAMES,
            "    #0  ntdll.dll+0x9f8a4",
            STOP,
        ];
        assert_eq!(
            stall_before_watchdog(&lines),
            Some(Stall {
                seconds: 25,
                frames: vec!["2215b10 (12 threads)".into(), "10 (1 thread)".into()],
            })
        );
    }

    #[test]
    fn no_stall_without_the_watchdog_stop_or_a_sample_before_it() {
        assert_eq!(stall_before_watchdog(&[HEAD, FRAMES]), None);
        assert_eq!(stall_before_watchdog(&[STOP, HEAD, FRAMES]), None);
        let other_stop =
            "larp: unhandled exception 0xc0000005 at larp-image-b99f876b74d4a77f.dll+0x123";
        assert_eq!(stall_before_watchdog(&[HEAD, FRAMES, other_stop]), None);
    }

    #[test]
    fn a_frame_cut_short_and_a_sample_without_title_frames_are_read() {
        let cut = "larp: stall frames: larp-image-b99f876b74d4a77f.dll+0x2215b10 (12 threads), larp-image-b99f876b74d4a77f.dll+0x2…";
        assert_eq!(stall_frames(cut), Some(vec!["2215b10 (12 threads)".into()]));
        let none = stall_before_watchdog(&[HEAD, "larp: stall frames: none in the title", STOP]);
        assert_eq!(
            none,
            Some(Stall {
                seconds: 25,
                frames: vec![]
            })
        );
        let said = none.unwrap().finding();
        assert_eq!(said.title, "The game stopped responding.");
        assert!(said.detail.contains("25 s"), "{}", said.detail);
    }

    #[test]
    fn the_diagnosis_says_the_game_stopped_responding_in_place_of_the_watchdog() {
        let found = crate::fix::diagnose::from_log_ids(&[HEAD, FRAMES, STOP]);
        let ids: Vec<&str> = found.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [LOG_LARP_STALL]);
        assert!(
            found[0].1.detail.contains("2215b10 (12 threads)"),
            "{:?}",
            found[0].1
        );
        let plain = crate::fix::diagnose::from_log_ids(&[STOP]);
        assert_eq!(plain[0].0, crate::fix::diagnose::LOG_LARP_CRASH);
    }

    #[test]
    fn stall_lines_are_told_from_others() {
        assert!(is_stall_line(HEAD) && is_stall_line(FRAMES));
        assert!(!is_stall_line(STOP) && !is_stall_line("    #0  ntdll.dll+0x9f8a4"));
    }
}
