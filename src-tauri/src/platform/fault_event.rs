// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Windows' own note of a program that faulted: the "Application Error" event 1000 in its
//! Application log, which it writes also when the program left no crash report of its own (a
//! fail-fast, or a fault outside the game's own handler). The event's data, in Windows' order:
//! the faulting application's name, version and timestamp, the faulting module's name, version
//! and timestamp, the exception code, the fault offset, the process id, the process's start
//! time, the application's path, the module's path, a report id and package names.
//!
//! Only the module's name and version, the code, the offset and the process id are read: the
//! other values hold paths, which can name the account's folder. Older Windows gives the values
//! unnamed (`<Data>...</Data>`), so they are read by their place.

// Only Windows writes such notes: elsewhere nothing reads them.
#![cfg_attr(not(windows), allow(dead_code))]

/// Where the faulting module's name stands among the event's values (`ModuleName`).
const MODULE_NAME: usize = 3;

/// Where the faulting module's version stands (`ModuleVersion`).
const MODULE_VERSION: usize = 4;

/// Where the exception code stands (`ExceptionCode`, hex, with or without `0x`).
const EXCEPTION_CODE: usize = 6;

/// Where the fault's offset in the module stands (`FaultingOffset`, hex, with or without `0x`).
const FAULT_OFFSET: usize = 7;

/// Where the faulting process's id stands (`ProcessId`, `0x` and hex).
const PROCESS_ID: usize = 8;

/// The most characters of the module's name and of its version a note keeps.
const MODULE_CHARS: usize = 64;

/// How the launcher's line of Windows' note begins (the exit code's finding looks for it).
pub(crate) const FAULT_NOTE_START: &str = "Windows noted the fault: ";

/// What Windows noted about a program that faulted.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct FaultEvent {
    /// The faulting module's bare file name.
    pub(crate) module: String,
    /// The faulting module's version, as Windows wrote it.
    pub(crate) module_version: String,
    /// The exception code.
    pub(crate) code: u32,
    /// Where in the module it faulted, from the module's start.
    pub(crate) offset: u64,
}

impl FaultEvent {
    /// The line the launcher writes to the job's log.
    pub(crate) fn line(&self) -> String {
        format!(
            "{FAULT_NOTE_START}module {} {}, code {:#010x}, at +{:#x}",
            self.module, self.module_version, self.code, self.offset
        )
    }
}

/// The newest note in `events` (Windows' events rendered as XML, newest first) of a process
/// whose id is one of `processes`.
pub(crate) fn of_process(events: &str, processes: &[u32]) -> Option<FaultEvent> {
    events
        .split("</Event>")
        .map(data_values)
        .find(|values| {
            values
                .get(PROCESS_ID)
                .and_then(|value| process_id(value))
                .is_some_and(|pid| processes.contains(&pid))
        })
        .and_then(|values| fault(&values))
}

/// The note in one event's values, when its code and offset read.
fn fault(values: &[String]) -> Option<FaultEvent> {
    Some(FaultEvent {
        module: bare_name(values.get(MODULE_NAME)?),
        module_version: kept(values.get(MODULE_VERSION)?, |c| {
            c.is_ascii_digit() || c == '.'
        }),
        code: u32::from_str_radix(unprefixed(values.get(EXCEPTION_CODE)?), 16).ok()?,
        offset: u64::from_str_radix(unprefixed(values.get(FAULT_OFFSET)?), 16).ok()?,
    })
}

/// The values of every `<Data>` element of one event, in their order (an empty one gives "").
fn data_values(event: &str) -> Vec<String> {
    let mut values = Vec::new();
    let mut rest = event;
    while let Some(start) = rest.find("<Data") {
        rest = &rest[start + "<Data".len()..];
        // `<DataItem` or another element whose name only begins the same.
        if !rest.starts_with(['>', ' ', '/']) {
            continue;
        }
        let Some(tag_end) = rest.find('>') else { break };
        if rest[..tag_end].ends_with('/') {
            values.push(String::new());
            rest = &rest[tag_end + 1..];
            continue;
        }
        rest = &rest[tag_end + 1..];
        let Some(close) = rest.find("</Data>") else {
            break;
        };
        values.push(unescaped(&rest[..close]));
        rest = &rest[close..];
    }
    values
}

/// XML's five escapes turned back into their characters.
fn unescaped(text: &str) -> String {
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

/// A process id as the event writes it: `0x` and hex, else decimal.
fn process_id(value: &str) -> Option<u32> {
    match value.strip_prefix("0x") {
        Some(hex) => u32::from_str_radix(hex, 16).ok(),
        None => value.parse().ok(),
    }
}

/// A hex number without its `0x`, if it has one.
fn unprefixed(value: &str) -> &str {
    value.strip_prefix("0x").unwrap_or(value)
}

/// A module's file name without its folder, in the characters a file name of a program part has.
fn bare_name(module: &str) -> String {
    let name = module.rsplit(['\\', '/']).next().unwrap_or(module);
    kept(name, |c| c.is_ascii_alphanumeric() || "._-+".contains(c))
}

/// The first [`MODULE_CHARS`] characters of `text` that `keep` lets through.
fn kept(text: &str, keep: impl Fn(char) -> bool) -> String {
    text.chars()
        .filter(|c| keep(*c))
        .take(MODULE_CHARS)
        .collect()
}

/// Windows' newest note of a fault of one of `processes` (the game's process and the ones it
/// started), when it wrote one lately. None on the other systems.
pub(crate) fn fault_event(processes: &[u32]) -> Option<FaultEvent> {
    #[cfg(windows)]
    {
        super::windows::newest_fault(processes)
    }
    #[cfg(not(windows))]
    {
        let _ = processes;
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An event as Windows 10 and later render it, its values named.
    const NAMED: &str = r#"<Event xmlns="http://schemas.microsoft.com/win/2004/08/events/event"><System><Provider Name="Application Error"/><EventID Qualifiers="0">1000</EventID></System><EventData><Data Name="AppName">vodka.exe</Data><Data Name="AppVersion">0.0.0.0</Data><Data Name="AppTimeStamp">00000000</Data><Data Name="ModuleName">larp-image-b99f876b74d4a77f.dll</Data><Data Name="ModuleVersion">1.0.2.1</Data><Data Name="ModTimeStamp">00000000</Data><Data Name="ExceptionCode">c0000409</Data><Data Name="FaultingOffset">0x00000000002eb40c</Data><Data Name="ProcessId">0x1f40</Data><Data Name="ProcessCreationTime">0x1db0000</Data><Data Name="AppPath">D:\Games\Account\vodka.exe</Data><Data Name="ModulePath">D:\Games\Account\larp-image-b99f876b74d4a77f.dll</Data><Data Name="IntegratorReportId">id</Data><Data Name="PackageFullName"></Data><Data Name="PackageRelativeAppId"/></EventData></Event>"#;

    /// The same note as older Windows renders it: the values unnamed, the offset without `0x`.
    const UNNAMED: &str = r#"<Event><System><EventID>1000</EventID></System><EventData><Data>vodka.exe</Data><Data>0.0.0.0</Data><Data>00000000</Data><Data>D:\Games\Account\ntdll.dll</Data><Data>10.0.19041.1</Data><Data>00000000</Data><Data>0xc0000005</Data><Data>000a1b2c</Data><Data>0x2a</Data><Data>0x1</Data></EventData></Event>"#;

    #[test]
    fn a_named_event_gives_the_module_code_and_offset() {
        let note = of_process(NAMED, &[0x1f40]).expect("a note");
        assert_eq!(
            note,
            FaultEvent {
                module: "larp-image-b99f876b74d4a77f.dll".into(),
                module_version: "1.0.2.1".into(),
                code: 0xC000_0409,
                offset: 0x2e_b40c,
            }
        );
    }

    #[test]
    fn an_unnamed_event_is_read_by_place_and_a_path_comes_out_bare() {
        let note = of_process(UNNAMED, &[42]).expect("a note");
        assert_eq!(note.module, "ntdll.dll");
        assert_eq!(note.code, 0xC000_0005);
        assert_eq!(note.offset, 0xa_1b2c);
    }

    #[test]
    fn the_note_of_one_of_the_games_processes_is_found_among_several() {
        let events = format!("{UNNAMED}{NAMED}");
        let note = of_process(&events, &[7, 0x1f40]).expect("a note");
        assert_eq!(note.code, 0xC000_0409);
        assert!(of_process(&events, &[7]).is_none(), "no note of process 7");
        assert!(of_process("", &[42]).is_none());
        assert!(of_process("<Event><EventData></EventData></Event>", &[0]).is_none());
    }

    #[test]
    fn the_line_names_no_path_or_account() {
        let line = of_process(UNNAMED, &[42]).expect("a note").line();
        assert_eq!(
            line,
            "Windows noted the fault: module ntdll.dll 10.0.19041.1, code 0xc0000005, at +0xa1b2c"
        );
        let named = of_process(NAMED, &[0x1f40]).expect("a note").line();
        for text in [line, named] {
            assert!(!text.contains("Account") && !text.contains('\\'), "{text}");
        }
    }

    #[test]
    fn escapes_and_empty_values_keep_the_places() {
        let event = NAMED.replace(
            "<Data Name=\"AppVersion\">0.0.0.0</Data>",
            "<Data Name=\"AppVersion\"/>",
        );
        let values = data_values(&event.replace("vodka.exe", "a&amp;b.exe"));
        assert_eq!(values[0], "a&b.exe");
        assert_eq!(values[1], "");
        assert_eq!(values[MODULE_NAME], "larp-image-b99f876b74d4a77f.dll");
    }

    #[test]
    fn no_note_is_found_off_windows_or_for_a_process_that_never_was() {
        assert!(fault_event(&[u32::MAX]).is_none());
    }
}
