// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What the anti-cheat's check of the PC came to, for the window to show with what the player can
//! do about it; the mark the anti-cheat asks the launcher to keep; and a join that comes before the
//! check is over (docs/ANTI-CHEAT.md).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

/// The file in the launcher's data folder that holds the mark. The uninstaller removes it
/// (`windows/hooks.nsh`).
const MARK_FILE: &str = "anti-cheat-mark.txt";
/// The longest mark kept, in bytes.
const MARK_MAX: usize = 1024;

/// The portal's answer to a join while the PC is still being checked.
const CHECKING: &str = "guard_checking";
const CONFLICT: u16 = 409;
/// How often such a join is sent again, and after how long.
const AGAIN_MAX: usize = 4;
const AGAIN_AFTER: Duration = Duration::from_secs(2);

/// Why a PC is not ready for the servers that ask for a checked one. The window has a text for
/// each (`servers.pcCheck` in src/i18n/messages/en/servers.ts).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Reason {
    SecureBootOff,
    LegacyBoot,
    TpmMissing,
    TpmOld,
    VirtualMachine,
    Linux,
    OtherLoader,
    BootKeys,
    Restart,
    /// Also for a reason this launcher does not know.
    #[serde(other)]
    NotConfirmed,
}

/// How the check of this PC ended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct PcCheck {
    /// None: the PC is ready.
    pub reason: Option<Reason>,
    /// Windows' memory integrity, which is recommended and never needed.
    pub memory_integrity: Option<bool>,
    /// Until when the portal lets this PC in all the same, in Unix seconds.
    pub pass_until: Option<i64>,
}

/// The newest one. It outlasts a Play: the PC stays as it is until it is restarted.
static NEWEST: Mutex<Option<PcCheck>> = Mutex::new(None);

pub(crate) fn newest() -> Option<PcCheck> {
    NEWEST.lock().ok()?.clone()
}

/// The anti-cheat said how the check ended. Without a level the launcher knows as passed, there is
/// always a reason.
pub(crate) fn ended(level: &str, reason: Option<Reason>, memory_integrity: Option<bool>) {
    let ready = matches!(level, "attested" | "attested-virtual");
    let reason = (!ready).then(|| reason.unwrap_or(Reason::NotConfirmed));
    if let Ok(mut newest) = NEWEST.lock() {
        *newest = Some(PcCheck {
            reason,
            memory_integrity,
            pass_until: None,
        });
    }
}

/// A join was granted, with a pass until then or without one.
pub(crate) fn granted(pass_until: Option<i64>) {
    if let (Ok(mut newest), Some(until)) = (NEWEST.lock(), pass_until) {
        if let Some(check) = newest.as_mut() {
            check.pass_until = Some(until);
        }
    }
}

/// Where the mark is kept.
pub(crate) fn mark_file() -> PathBuf {
    crate::core::dirs::settings_folder().join(MARK_FILE)
}

/// The mark kept, if there is one that can be one.
pub(crate) fn mark(file: &Path) -> Option<String> {
    let mark = std::fs::read_to_string(file).ok()?;
    valid(&mark).then_some(mark)
}

/// Keeps `mark` instead of any earlier one.
pub(crate) fn keep_mark(file: &Path, mark: &str) {
    if valid(mark) {
        let _ = std::fs::write(file, mark);
    }
}

fn valid(mark: &str) -> bool {
    !mark.is_empty() && mark.len() <= MARK_MAX && mark.bytes().all(|byte| byte.is_ascii_graphic())
}

/// What came of sending a request.
type Sent = Result<ureq::Response, Box<ureq::Error>>;

/// Sends a join, and sends it again in a moment while the portal says that the PC is still being
/// checked. After a few tries its last answer stands.
pub(super) fn past_check(send: impl Fn() -> Sent) -> Sent {
    past_check_after(AGAIN_AFTER, send)
}

fn past_check_after(wait: Duration, send: impl Fn() -> Sent) -> Sent {
    for _ in 0..AGAIN_MAX {
        match send().map_err(|error| *error) {
            Err(ureq::Error::Status(CONFLICT, response)) => {
                let body = response.into_string().unwrap_or_default();
                if !is_checking(&body) {
                    let same = ureq::Response::new(CONFLICT, "Conflict", &body)?;
                    return Err(ureq::Error::Status(CONFLICT, same).into());
                }
                std::thread::sleep(wait);
            }
            other => return other.map_err(Box::new),
        }
    }
    send()
}

fn is_checking(body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(body)
        .is_ok_and(|body| body["error"]["code"] == CHECKING)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    #[test]
    fn the_window_hears_why_and_until_when() {
        let reason = |word: &str| serde_json::from_value::<Reason>(word.into()).unwrap();
        assert_eq!(reason("secure_boot_off"), Reason::SecureBootOff);
        assert_eq!(reason("a word of next year"), Reason::NotConfirmed);
        for word in [
            "legacy_boot",
            "tpm_missing",
            "tpm_old",
            "virtual_machine",
            "linux",
        ] {
            assert_eq!(serde_json::to_value(reason(word)).unwrap(), word);
        }
        ended("attested", None, Some(false));
        assert_eq!(newest().unwrap().reason, None);
        ended("a level of next year", None, None);
        assert_eq!(newest().unwrap().reason, Some(Reason::NotConfirmed));
        granted(None);
        assert_eq!(newest().unwrap().pass_until, None);
        granted(Some(7));
        assert_eq!(newest().unwrap().pass_until, Some(7));
    }

    #[test]
    fn one_mark_is_kept_and_only_one_that_can_be_one() {
        let file = std::env::temp_dir().join(format!("romevi-mark-{}", std::process::id()));
        let _ = std::fs::remove_file(&file);
        assert_eq!(mark(&file), None);
        for (said, kept) in [
            ("first", "first"),
            ("second", "second"),
            ("", "second"),
            ("two\nlines", "second"),
        ] {
            keep_mark(&file, said);
            assert_eq!(mark(&file).as_deref(), Some(kept));
        }
        std::fs::write(&file, "x".repeat(MARK_MAX + 1)).unwrap();
        assert_eq!(mark(&file), None);
        std::fs::remove_file(&file).unwrap();
    }

    #[test]
    fn a_join_waits_out_the_check_and_nothing_else() {
        let sent = Cell::new(0);
        let answer = |status, code: &str| {
            let body = format!(r#"{{"error":{{"code":"{code}","message":"m"}}}}"#);
            ureq::Response::new(status, "", &body).map_err(Box::new)
        };
        let past = |checking: usize, then: &dyn Fn() -> Sent| {
            sent.set(0);
            past_check_after(Duration::ZERO, || {
                sent.set(sent.get() + 1);
                if sent.get() <= checking {
                    let checking = answer(CONFLICT, CHECKING)?;
                    return Err(ureq::Error::Status(CONFLICT, checking).into());
                }
                then()
            })
        };
        assert!(past(2, &|| answer(200, "")).is_ok());
        assert_eq!(sent.get(), 3);
        // Another refusal is not repeated, and keeps its words.
        let refused = past(0, &|| {
            let other = answer(CONFLICT, "other")?;
            Err(ureq::Error::Status(CONFLICT, other).into())
        });
        let Err(ureq::Error::Status(CONFLICT, response)) = refused.map_err(|error| *error) else {
            panic!("refused");
        };
        assert!(response.into_string().unwrap().contains("other"));
        assert_eq!(sent.get(), 1);
        // It ends some time.
        assert!(past(usize::MAX, &|| answer(200, "")).is_err());
        assert_eq!(sent.get(), AGAIN_MAX + 1);
    }
}
