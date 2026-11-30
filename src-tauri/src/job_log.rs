//! The last output of a project's job, kept on disk after the window closes, so
//! `scripts\vilauncher-agent.mjs log <repo>` can read it: `<workspace>\logs\<slug>.log`.
//! Each job overwrites its project's file. The file holds a header line (the
//! time and the final stage), then the last 2000 lines of the job's output.
//! A Play's log is also kept in `<workspace>\logs\play\<slug>.log`, which only the next
//! Play overwrites: that is the newest recorded session's log, for the benchmark's share.
//! Nothing here is under `data\`, and the user's name and folders are scrubbed.

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

/// The most job lines kept in a log file (the header line is extra).
pub(crate) const MAX_LINES: usize = 2000;

/// Writes the log for `slug` (the project's folder name under `repos\`), with `private`
/// ([`crate::report::private_text`]) scrubbed out. Failures are ignored: a log that cannot
/// be written must never break a job. `play`: the job was a Play, so its log is kept in
/// `logs\play\` too.
pub(crate) fn write(
    workspace: &Path,
    slug: &str,
    stage: &str,
    lines: &[String],
    private: &[String],
    play: bool,
) {
    let mut text = format!("== {} | {}\n", utc_now(), stage.trim());
    let start = lines.len().saturating_sub(MAX_LINES);
    for line in &lines[start..] {
        text.push_str(line);
        text.push('\n');
    }
    let text = crate::report::scrub(&text, private);
    let logs = workspace.join("logs");
    put(&logs, slug, &text);
    if play {
        put(&logs.join("play"), slug, &text);
    }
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
        .and_then(|_| std::fs::rename(&temporary, &path))
        .is_err()
    {
        let _ = std::fs::remove_file(&temporary);
    }
}

/// The log's file name for `slug`, with anything but letters, digits, `-`, `_` and `.` made `_`.
fn file_name(slug: &str) -> String {
    slug.chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' || c == '.' {
                c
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
/// since 1970), or None when no Play has written one yet.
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
    let days = (secs / 86_400) as i64;
    let rem = secs % 86_400;
    // Days since 1970-01-01 to a civil date (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02} {:02}:{:02}:{:02} UTC",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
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
        write(&dir, "owner/x", "Play", &lines, &[], true);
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
        );
        assert_eq!(read_tail(&dir, "owner/x", 3).unwrap(), vec!["updated"]);
        assert_eq!(read_play_tail(&dir, "owner/x", 3).unwrap().1, play);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn only_the_last_lines_are_kept_and_names_are_scrubbed() {
        let dir = std::env::temp_dir().join(format!("vil-job-log-{}", std::process::id()));
        let lines: Vec<String> = (0..MAX_LINES + 5).map(|i| format!("line {i}")).collect();
        write(&dir, "owner/x", "Install failed", &lines, &[], false);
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
        let private = crate::report::private_text(&dir, chosen);
        let lines = [
            r"Reading E:\Games\GTA\GTA5.exe",
            "Reading e:/games/gta/update/update.rpf",
            r"Built in D:\VIL\Custom\repos\owner_x",
            r"Shaders in F:\Cache\owner_x",
            "adapter 00:1A:2B:3C:4D:5E, user 76561198012345678 [U:1:52079950]",
            "commit 0123456789abcdef0123456789abcdef01234567 ok",
        ]
        .map(String::from);
        write(&dir, "owner/x", "Play", &lines, &private, true);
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
}
