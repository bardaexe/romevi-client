// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! How the game ended when nothing else in its output says why. A game whose own crash handler
//! ends it before the runtime's report, or one Windows ends, leaves only its exit code
//! (`larp.exe ended with exit code: 0xc0000409`). The code says what kind of stop it was, and
//! the newest first-chance exception the runtime printed before it is a lead: when its code is
//! the exit code, that exception most likely ended the game.

use crate::fix::diagnose::Finding;

/// The id of the finding for a game that ended with only its exit code to tell why.
pub(crate) const LOG_EXIT_CODE: &str = "log-exit-code";

/// What the launcher writes when the game's process ended with an error (Rust's `ExitStatus`).
const EXIT_CODE_TOKEN: &str = "ended with exit code: ";

/// What the game runtime's crash reporter writes for an exception a handler may still take.
const FIRST_CHANCE_TOKEN: &str = "first-chance exception ";

/// What the launcher writes before Windows' own note of the fault (platform/fault_event.rs).
const WINDOWS_FAULT_TOKEN: &str = crate::platform::FAULT_NOTE_START;

/// Exit codes at and above this are Windows status codes of errors (`0xC...`): a stop the
/// process did not choose. Smaller ones are a program's own exit codes.
const ERROR_STATUS: u32 = 0xC000_0000;

/// `DBG_TERMINATE_PROCESS`: a debugger ended the process.
const DEBUGGER_ENDED: u32 = 0x4001_0004;

/// The most characters of the exception line the finding quotes.
const LEAD_CHARS: usize = 200;

/// Windows status codes and what they mean for the player.
const MEANINGS: &[(u32, &str)] = &[
    (
        0xC000_0005,
        msg_str!("an access violation: the game used memory it does not own"),
    ),
    (
        0xC000_0006,
        msg_str!("a page of a file could not be read into memory, which points at the drive"),
    ),
    (0xC000_0017, msg_str!("Windows had no memory left to give")),
    (
        0xC000_001D,
        msg_str!("an instruction this processor does not have"),
    ),
    (0xC000_00FD, msg_str!("a stack overflow")),
    (
        0xC000_012D,
        msg_str!("Windows had no memory left to give (RAM and page file)"),
    ),
    (
        0xC000_0142,
        msg_str!("a program file the game loads could not start"),
    ),
    (
        0xC000_0374,
        msg_str!("its memory was found damaged (heap corruption)"),
    ),
    (
        0xC000_0409,
        msg_str!("it stopped itself at once on a check that failed (fail-fast)"),
    ),
    (DEBUGGER_ENDED, msg_str!("a debugger ended it")),
];

/// The exit code in a launcher line `... ended with exit code: 0x...`.
pub(crate) fn exit_code(line: &str) -> Option<u32> {
    let (_, rest) = line.split_once(EXIT_CODE_TOKEN)?;
    let word = rest.split_whitespace().next()?;
    match word.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => word.parse::<i64>().ok().map(|code| code as u32),
    }
}

/// Whether exit code `code` is one the finding explains: a stop the process did not choose.
pub(crate) fn is_unchosen_stop(code: u32) -> bool {
    code >= ERROR_STATUS || MEANINGS.iter().any(|(known, _)| *known == code)
}

/// What `code` means, for a code that is an error the process did not choose.
fn meaning(code: u32) -> Option<String> {
    if let Some((_, words)) = MEANINGS.iter().find(|(known, _)| *known == code) {
        return Some((*words).to_owned());
    }
    (code >= ERROR_STATUS).then(|| msg!("Windows error {code:#010x}"))
}

/// What Windows noted about the fault, from the launcher's line of it: the newest in `lines`.
fn windows_note<S: AsRef<str>>(lines: &[S]) -> Option<String> {
    lines.iter().rev().find_map(|line| {
        let (_, noted) = line.as_ref().split_once(WINDOWS_FAULT_TOKEN)?;
        Some(noted.trim().chars().take(LEAD_CHARS).collect())
    })
}

/// The exception code of a first-chance line (`larp: first-chance exception 0xc0000005 at ...`).
fn exception_code(line: &str) -> Option<u32> {
    let (_, rest) = line.split_once(FIRST_CHANCE_TOKEN)?;
    let hex = rest.split_whitespace().next()?.strip_prefix("0x")?;
    u32::from_str_radix(hex, 16).ok()
}

/// The finding for a game that ended with an error exit code, from its output `lines`: none
/// when no such exit is there.
pub(crate) fn exit_code_finding<S: AsRef<str>>(lines: &[S]) -> Option<(&'static str, Finding)> {
    let code = lines
        .iter()
        .rev()
        .find_map(|line| exit_code(line.as_ref()))?;
    let what = meaning(code)?;
    let lead = lines
        .iter()
        .rev()
        .map(AsRef::as_ref)
        .find(|line| exception_code(line).is_some());
    let noted = windows_note(lines);
    let detail = match lead {
        Some(line) => {
            let quoted: String = line.trim().chars().take(LEAD_CHARS).collect();
            let tie = if exception_code(line) == Some(code) {
                msg_str!("It has the exit code's number, so it most likely ended the game.")
            } else {
                msg_str!("The game went on after it, so it is a lead, not surely the cause.")
            };
            match noted {
                Some(noted) => msg!(
                    "The game ended with exit code {code:#010x}: {what}. It wrote no crash report. The last exception it met was: {quoted}. {tie} Windows noted the fault too: {noted}. Send the report: it has the exit code and the game's last lines."
                ),
                None => msg!(
                    "The game ended with exit code {code:#010x}: {what}. It wrote no crash report. The last exception it met was: {quoted}. {tie} Send the report: it has the exit code and the game's last lines."
                ),
            }
        }
        None => match noted {
            Some(noted) => msg!(
                "The game ended with exit code {code:#010x}: {what}. It wrote no crash report and met no exception before. Windows noted the fault: {noted}. Send the report: it has the exit code and the game's last lines."
            ),
            None => msg!(
                "The game ended with exit code {code:#010x}: {what}. It wrote no crash report and met no exception before. Send the report: it has the exit code and the game's last lines."
            ),
        },
    };
    Some((
        LOG_EXIT_CODE,
        Finding {
            title: msg_str!("The game closed without a crash report.").to_string(),
            detail,
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        },
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    const EXIT: &str = "ERROR: larp.exe ended with exit code: 0xc0000409";
    const FIRST_CHANCE: &str =
        "larp: first-chance exception 0xc0000409 at larp-image-b99f876b74d4a77f.dll+0x1234";

    #[test]
    fn the_exit_code_is_read_from_the_launchers_line() {
        assert_eq!(exit_code(EXIT), Some(0xC000_0409));
        assert_eq!(exit_code("\"larp.exe\" ended with exit code: 1"), Some(1));
        assert_eq!(exit_code("the game ended"), None);
    }

    #[test]
    fn a_programs_own_exit_code_is_no_finding() {
        assert!(exit_code_finding(&["\"larp.exe\" ended with exit code: 1"]).is_none());
        assert!(exit_code_finding(&["no exit here"]).is_none());
    }

    #[test]
    fn an_exception_with_the_exit_codes_number_is_named_as_the_cause() {
        let (id, finding) = exit_code_finding(&[FIRST_CHANCE, EXIT]).expect("a finding");
        assert_eq!(id, LOG_EXIT_CODE);
        assert!(
            finding.detail.contains("0xc0000409: it stopped itself"),
            "{}",
            finding.detail
        );
        assert!(finding.detail.contains("dll+0x1234"), "{}", finding.detail);
        assert!(
            finding.detail.contains("most likely ended the game"),
            "{}",
            finding.detail
        );
    }

    #[test]
    fn another_exception_is_only_a_lead() {
        let earlier = FIRST_CHANCE.replace("0xc0000409", "0xc0000005");
        let (_, finding) = exit_code_finding(&[earlier.as_str(), EXIT]).expect("a finding");
        assert!(finding.detail.contains("a lead"), "{}", finding.detail);
    }

    #[test]
    fn windows_note_of_the_fault_is_quoted_when_the_log_has_it() {
        const NOTE: &str =
            "Windows noted the fault: module ntdll.dll 10.0.19041.1, code 0xc0000409, at +0xa1b2c";
        let (_, alone) = exit_code_finding(&[NOTE, EXIT]).expect("a finding");
        assert!(
            alone
                .detail
                .contains("met no exception before. Windows noted the fault: module ntdll.dll"),
            "{}",
            alone.detail
        );
        let (_, led) = exit_code_finding(&[FIRST_CHANCE, NOTE, EXIT]).expect("a finding");
        assert!(
            led.detail
                .contains("Windows noted the fault too: module ntdll.dll 10.0.19041.1, code 0xc0000409, at +0xa1b2c."),
            "{}",
            led.detail
        );
        let (_, without) = exit_code_finding(&[EXIT]).expect("a finding");
        assert_eq!(
            without.detail,
            "The game ended with exit code 0xc0000409: it stopped itself at once on a check that failed (fail-fast). It wrote no crash report and met no exception before. Send the report: it has the exit code and the game's last lines."
        );
    }

    #[test]
    fn only_a_stop_the_game_did_not_choose_is_looked_up() {
        assert!(is_unchosen_stop(0xC000_0409));
        assert!(is_unchosen_stop(DEBUGGER_ENDED));
        assert!(!is_unchosen_stop(1));
    }

    #[test]
    fn an_unknown_error_code_is_named_by_its_number() {
        let (_, finding) =
            exit_code_finding(&["larp.exe ended with exit code: 0xc0000999"]).expect("a finding");
        assert!(
            finding.detail.contains("Windows error 0xc0000999"),
            "{}",
            finding.detail
        );
        assert!(
            finding.detail.contains("met no exception"),
            "{}",
            finding.detail
        );
    }

    #[test]
    fn the_diagnosis_gives_it_only_when_nothing_else_explains_the_end() {
        let alone = crate::fix::diagnose::from_log_ids(&[EXIT]);
        let ids: Vec<&str> = alone.iter().map(|(id, _)| *id).collect();
        assert_eq!(ids, [LOG_EXIT_CODE]);
        let device = crate::fix::diagnose::from_log_ids(&[
            "ERROR: larp.exe ended with exit code: 0x887a0005",
        ]);
        assert!(device.iter().all(|(id, _)| *id != LOG_EXIT_CODE));
        let crashed = crate::fix::diagnose::from_log_ids(&[
            "larp: unhandled exception 0xc0000409 at larp-image-b99f876b74d4a77f.dll+0x123",
            EXIT,
        ]);
        assert!(crashed.iter().all(|(id, _)| *id != LOG_EXIT_CODE));
    }
}
