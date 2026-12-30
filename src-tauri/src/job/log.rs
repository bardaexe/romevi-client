// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The last output of a project's job, kept on disk after the window closes, so
//! `scripts\romevi-agent.mjs log <repo>` can read it: `<workspace>\logs\<slug>.log`.
//! Each job overwrites its project's file. The file holds a header line (the
//! time and the final stage), then the last 2000 lines of the job's output.
//! A Play's log is also kept in `<workspace>\logs\play\<slug>.log`, which only the next
//! Play overwrites: that is the newest recorded session's log, for the benchmark's share.
//! With Developer mode's log history on, each job's log is also kept as
//! `<workspace>\logs\history\<slug>\<time>-<stage>.log`, the newest [`HISTORY_KEEP`] per project.
//! Nothing here is under `data\`, and the user's name and folders are scrubbed.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The most job lines kept in a log file (the header line is extra).
pub(crate) const MAX_LINES: usize = 2000;

/// The most logs kept per project in `logs\history\<slug>\` (Developer mode); older ones are removed.
pub(crate) const HISTORY_KEEP: usize = 30;

/// The most characters of a job's stage kept in a history log's file name.
const MAX_STAGE_CHARS: usize = 40;

/// Seconds in a day.
const SECS_PER_DAY: u64 = 86_400;

/// Seconds in an hour.
const SECS_PER_HOUR: u64 = 3600;

/// Seconds in a minute (and minutes in an hour).
const SECS_PER_MINUTE: u64 = 60;

/// Writes the log for `slug` (the project's folder name under `repos\`), with `private`
/// ([`crate::fix::report::private_text`]) scrubbed out. Failures are ignored: a log that cannot
/// be written must never break a job. `play`: the job was a Play, so its log is kept in
/// `logs\play\` too. `history`: Developer mode keeps a copy in `logs\history\<slug>\`.
pub(crate) fn write(
    workspace: &Path,
    slug: &str,
    stage: &str,
    lines: &[String],
    private: &[String],
    play: bool,
    history: bool,
) {
    let mut text = format!("== {} | {}\n", utc_now(), stage.trim());
    let start = lines.len().saturating_sub(MAX_LINES);
    for line in &lines[start..] {
        text.push_str(line);
        text.push('\n');
    }
    let text = crate::core::scrub::scrub(&text, private);
    let logs = workspace.join("logs");
    put(&logs, slug, &text);
    if play {
        put(&logs.join("play"), slug, &text);
    }
    if history {
        keep_in_history(&logs.join("history").join(file_name(slug)), stage, &text);
    }
}

/// Writes `text` as `<dir>\<UTC time>-<stage>.log`, then removes all but the newest
/// [`HISTORY_KEEP`] logs there. The names sort by time.
fn keep_in_history(dir: &Path, stage: &str, text: &str) {
    let stamp = history_stamp(SystemTime::now());
    let stage: String = file_name(stage.trim())
        .chars()
        .take(MAX_STAGE_CHARS)
        .collect::<String>()
        .trim_matches('_')
        .to_ascii_lowercase();
    put(dir, &format!("{stamp}-{stage}"), text);
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut names: Vec<String> = entries
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .filter(|name| name.ends_with(".log"))
        .collect();
    names.sort();
    let extra = names.len().saturating_sub(HISTORY_KEEP);
    for name in &names[..extra] {
        let _ = std::fs::remove_file(dir.join(name));
    }
}

/// `20261201T093012Z`: a file-name-safe UTC time that sorts as text.
pub(crate) fn history_stamp(at: SystemTime) -> String {
    let secs = at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs());
    let (days, rest) = (secs / SECS_PER_DAY, secs % SECS_PER_DAY);
    let (year, month, day) = civil_from_days(days as i64);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rest / SECS_PER_HOUR,
        rest / SECS_PER_MINUTE % SECS_PER_MINUTE,
        rest % SECS_PER_MINUTE
    )
}

/// Days from 0000-03-01, where the algorithm's eras start, to 1970-01-01.
const DAYS_TO_EPOCH: i64 = 719_468;
/// Days in an era: the 400 years after which the Gregorian calendar repeats.
const DAYS_PER_ERA: i64 = 146_097;
/// Years in an era.
const YEARS_PER_ERA: i64 = 400;
/// Days in a century without its fourth-century leap day.
const DAYS_PER_CENTURY: i64 = 36_524;
/// Days in four years with their leap day.
const DAYS_PER_FOUR_YEARS: i64 = 1461;
/// Days in a common year.
const DAYS_PER_YEAR: i64 = 365;
/// Every this many years is a leap year...
const LEAP_EVERY: i64 = 4;
/// ...except every century.
const YEARS_PER_CENTURY: i64 = 100;
/// The days of five months from March (March to July, and again August to December).
const DAYS_PER_FIVE_MONTHS: i64 = 153;
/// The months in a group of [`DAYS_PER_FIVE_MONTHS`].
const MONTHS_PER_GROUP: i64 = 5;
/// The algorithm's year starts in March: months March to December come first.
const MARCH_TO_DECEMBER: i64 = 10;
/// March's month number.
const MARCH: i64 = 3;
/// Months in a year.
const MONTHS_PER_YEAR: i64 = 12;
/// February's month number: January and February belong to the next calendar year.
const FEBRUARY: u32 = 2;

/// The calendar date of a day count since 1970-01-01 (Howard Hinnant's algorithm).
fn civil_from_days(days_since_epoch: i64) -> (i64, u32, u32) {
    let days = days_since_epoch + DAYS_TO_EPOCH;
    let era = days.div_euclid(DAYS_PER_ERA);
    let day_of_era = days.rem_euclid(DAYS_PER_ERA);
    let year_of_era = (day_of_era - day_of_era / (DAYS_PER_FOUR_YEARS - 1)
        + day_of_era / DAYS_PER_CENTURY
        - day_of_era / (DAYS_PER_ERA - 1))
        / DAYS_PER_YEAR;
    let day_of_year = day_of_era
        - (DAYS_PER_YEAR * year_of_era + year_of_era / LEAP_EVERY
            - year_of_era / YEARS_PER_CENTURY);
    let month_from_march = (MONTHS_PER_GROUP * day_of_year + 2) / DAYS_PER_FIVE_MONTHS;
    let day =
        (day_of_year - (DAYS_PER_FIVE_MONTHS * month_from_march + 2) / MONTHS_PER_GROUP + 1) as u32;
    let month = if month_from_march < MARCH_TO_DECEMBER {
        month_from_march + MARCH
    } else {
        month_from_march + MARCH - MONTHS_PER_YEAR
    } as u32;
    (
        year_of_era + era * YEARS_PER_ERA + i64::from(month <= FEBRUARY),
        month,
        day,
    )
}

/// Writes `text` as `dir\<slug>.log` through a temporary file.
fn put(dir: &Path, slug: &str, text: &str) {
    if std::fs::create_dir_all(dir).is_err() {
        return;
    }
    let name = file_name(slug);
    let path = dir.join(format!("{name}.log"));
    let temporary = dir.join(format!("{name}.log.tmp"));
    if std::fs::write(&temporary, text)
        .and_then(|_| crate::platform::rename_when_free(&temporary, &path))
        .is_err()
    {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// The log's file name for `slug`, with anything but letters, digits, `-`, `_` and `.` made `_`.
pub(crate) fn file_name(slug: &str) -> String {
    slug.chars()
        .map(|character| {
            if character.is_ascii_alphanumeric()
                || character == '-'
                || character == '_'
                || character == '.'
            {
                character
            } else {
                '_'
            }
        })
        .collect()
}

/// The last `count` lines of a project's log file, or None when there is no log yet.
/// The header line is not returned; the file is already scrubbed when it is written.
pub(crate) fn read_tail(workspace: &Path, slug: &str, count: usize) -> Option<Vec<String>> {
    let path = workspace
        .join("logs")
        .join(format!("{}.log", file_name(slug)));
    tail_of(&path, count)
}

/// The last `count` lines of the project's last Play log, and when it was written (seconds
/// since 1970), or None when no Play has written one yet. Only the tests read it back now (the
/// benchmark no longer attaches logs).
#[cfg(test)]
pub(crate) fn read_play_tail(
    workspace: &Path,
    slug: &str,
    count: usize,
) -> Option<(u64, Vec<String>)> {
    let path = workspace
        .join("logs")
        .join("play")
        .join(format!("{}.log", file_name(slug)));
    let written = std::fs::metadata(&path)
        .and_then(|m| m.modified())
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()?
        .as_secs();
    Some((written, tail_of(&path, count)?))
}

fn tail_of(path: &Path, count: usize) -> Option<Vec<String>> {
    let text = std::fs::read_to_string(path).ok()?;
    let lines: Vec<String> = text.lines().skip(1).map(str::to_owned).collect();
    let start = lines.len().saturating_sub(count);
    Some(lines[start..].to_vec())
}

/// The current time as `YYYY-MM-DD HH:MM:SS UTC`.
fn utc_now() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let rem = secs % SECS_PER_DAY;
    let (year, month, day) = civil_from_days((secs / SECS_PER_DAY) as i64);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / SECS_PER_HOUR,
        rem % SECS_PER_HOUR / SECS_PER_MINUTE,
        rem % SECS_PER_MINUTE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utc_text_is_a_plain_date_and_time() {
        let text = utc_now();
        assert_eq!(text.len(), "2026-01-01 00:00:00 UTC".len(), "{text}");
        assert!(text.starts_with("20"), "{text}");
        assert!(text.ends_with(" UTC"));
    }

    #[test]
    fn the_tail_of_a_log_is_read_without_its_header() {
        let dir = std::env::temp_dir().join(format!("vil-job-tail-{}", std::process::id()));
        assert!(read_tail(&dir, "owner/x", 5).is_none(), "no log yet");
        let lines: Vec<String> = (0..10).map(|i| format!("line {i}")).collect();
        write(&dir, "owner/x", "Play", &lines, &[], true, false);
        let tail = read_tail(&dir, "owner/x", 3).unwrap();
        assert_eq!(tail, vec!["line 7", "line 8", "line 9"]);
        let (_, play) = read_play_tail(&dir, "owner/x", 3).unwrap();
        assert_eq!(play, tail);
        // Another job overwrites the last job's log, never the Play's.
        write(
            &dir,
            "owner/x",
            "Update",
            &["updated".to_string()],
            &[],
            false,
            false,
        );
        assert_eq!(read_tail(&dir, "owner/x", 3).unwrap(), vec!["updated"]);
        assert_eq!(read_play_tail(&dir, "owner/x", 3).unwrap().1, play);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_last_lines_are_kept_and_names_are_scrubbed() {
        let dir = std::env::temp_dir().join(format!("vil-job-log-{}", std::process::id()));
        let lines: Vec<String> = (0..MAX_LINES + 5).map(|i| format!("line {i}")).collect();
        write(&dir, "owner/x", "Install failed", &lines, &[], false, false);
        let text = std::fs::read_to_string(dir.join("logs").join("owner_x.log")).unwrap();
        assert!(text.starts_with("== "));
        assert!(text.contains("| Install failed"));
        assert!(!text.contains("line 4\n"));
        assert!(text.contains(&format!("line {}\n", MAX_LINES + 4)));
        assert_eq!(text.lines().count(), MAX_LINES + 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_game_folder_and_a_custom_install_folder_never_reach_the_log() {
        let dir = std::env::temp_dir().join(format!("vil-job-private-{}", std::process::id()));
        // The settings as `Saved::chosen_dirs` gives them: install, cache, saves, game.
        let chosen = [r"D:\VIL\Custom", r"F:\Cache", "", r"E:\Games\GTA\"].map(String::from);
        let private = crate::fix::report::private_text(&dir, chosen);
        let lines = [
            r"Reading E:\Games\GTA\GTA5.exe",
            "Reading e:/games/gta/update/update.rpf",
            r"Built in D:\VIL\Custom\repos\owner_x",
            r"Shaders in F:\Cache\owner_x",
            "adapter 00:1A:2B:3C:4D:5E, user 76561198012345678 [U:1:52079950]",
            "commit 0123456789abcdef0123456789abcdef01234567 ok",
        ]
        .map(String::from);
        write(&dir, "owner/x", "Play", &lines, &private, true, false);
        let text = std::fs::read_to_string(dir.join("logs").join("owner_x.log")).unwrap();
        let lower = text.to_lowercase();
        for secret in [
            r"e:\games\gta",
            "e:/games/gta",
            r"d:\vil\custom",
            r"f:\cache",
            "00:1a:2b",
            "76561198012345678",
            "52079950",
        ] {
            assert!(!lower.contains(secret), "{secret} in {text}");
        }
        assert!(text.contains(r"Reading <private>\GTA5.exe"), "{text}");
        assert!(text.contains(r"<private>\repos\owner_x"), "{text}");
        assert!(text.contains("commit 0123456789abcdef0123456789abcdef01234567 ok"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_keeps_the_newest_logs() {
        let dir = std::env::temp_dir().join(format!("vil-job-log-history-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let history = dir.join("logs").join("history").join("owner_x");
        std::fs::create_dir_all(&history).unwrap();
        for n in 0..HISTORY_KEEP + 5 {
            std::fs::write(history.join(format!("19700101T0000{n:02}Z-old.log")), "old").unwrap();
        }
        write(
            &dir,
            "owner/x",
            "Install failed",
            &["boom".into()],
            &[],
            false,
            true,
        );
        let mut names: Vec<String> = std::fs::read_dir(&history)
            .unwrap()
            .map(|e| e.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        assert_eq!(names.len(), HISTORY_KEEP);
        assert!(names.last().unwrap().ends_with("-install_failed.log"));
        assert!(!names.contains(&"19700101T000000Z-old.log".to_string()));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn history_stamps_sort_as_time() {
        let at = UNIX_EPOCH + std::time::Duration::from_secs(1_764_581_412);
        assert_eq!(history_stamp(at), "20251201T093012Z");
    }
}
