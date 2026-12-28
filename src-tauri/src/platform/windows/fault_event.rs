// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Reading Windows' Application log for its note of a program that faulted (the "Application
//! Error" event 1000), with the Event Log API: no program is started.

use crate::platform::fault_event::{of_process, FaultEvent};
use windows_sys::Win32::System::EventLog::EVT_HANDLE;

/// How old, at most, a note may be to belong to the game that just ended, in milliseconds.
const FAULT_EVENT_MAX_AGE_MS: u32 = 5 * 60 * 1000;

/// The most notes read, newest first.
const FAULT_EVENTS_READ: u32 = 16;

/// How long the read of the notes may wait for the log, in milliseconds.
const FAULT_EVENTS_WAIT_MS: u32 = 2000;

/// How many times the log is read: Windows may write its note a moment after the program ended.
/// Needs checking on Windows.
const FAULT_EVENT_TRIES: u32 = 3;

/// The pause between two reads of the log.
const FAULT_EVENT_RETRY_GAP: std::time::Duration = std::time::Duration::from_millis(250);

/// The log the notes are in.
const LOG: &str = "Application";

/// Windows' newest note of a fault of one of `processes`, read a few times while it is missing.
pub(crate) fn newest_fault(processes: &[u32]) -> Option<FaultEvent> {
    for attempt in 0..FAULT_EVENT_TRIES {
        if attempt > 0 {
            std::thread::sleep(FAULT_EVENT_RETRY_GAP);
        }
        if let Some(note) = of_process(&recent_notes(), processes) {
            return Some(note);
        }
    }
    None
}

/// The query of the recent notes of faults, as Windows' XPath subset writes it.
fn query() -> String {
    format!(
        "*[System[Provider[@Name='Application Error'] and (EventID=1000) and TimeCreated[timediff(@SystemTime) <= {FAULT_EVENT_MAX_AGE_MS}]]]"
    )
}

/// The recent notes as XML, newest first; empty when the log cannot be read.
fn recent_notes() -> String {
    use windows_sys::Win32::System::EventLog::{
        EvtClose, EvtNext, EvtQuery, EvtQueryChannelPath, EvtQueryReverseDirection,
    };
    let wide = |text: &str| text.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let (path, query) = (wide(LOG), wide(&query()));
    let mut events: Vec<EVT_HANDLE> = vec![0; FAULT_EVENTS_READ as usize];
    let mut returned = 0u32;
    // SAFETY: the strings end in a zero and live through the calls; `events` has room for the
    // count given; every handle returned is closed once.
    unsafe {
        let results = EvtQuery(
            0,
            path.as_ptr(),
            query.as_ptr(),
            EvtQueryChannelPath | EvtQueryReverseDirection,
        );
        if results == 0 {
            return String::new();
        }
        let read = EvtNext(
            results,
            FAULT_EVENTS_READ,
            events.as_mut_ptr(),
            FAULT_EVENTS_WAIT_MS,
            0,
            &mut returned,
        ) != 0;
        let count = if read { returned as usize } else { 0 };
        let notes: String = events[..count.min(events.len())]
            .iter()
            .map(|event| {
                let xml = rendered(*event);
                EvtClose(*event);
                xml
            })
            .collect();
        EvtClose(results);
        notes
    }
}

/// One event rendered as XML; empty when it cannot be.
fn rendered(event: EVT_HANDLE) -> String {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_INSUFFICIENT_BUFFER};
    use windows_sys::Win32::System::EventLog::{EvtRender, EvtRenderEventXml};
    let (mut used, mut properties) = (0u32, 0u32);
    // SAFETY: the first call asks only for the size; the second gets a buffer of that many bytes.
    unsafe {
        let sized = EvtRender(
            0,
            event,
            EvtRenderEventXml,
            0,
            std::ptr::null_mut(),
            &mut used,
            &mut properties,
        ) != 0;
        if sized || GetLastError() != ERROR_INSUFFICIENT_BUFFER || used == 0 {
            return String::new();
        }
        let mut buffer = vec![0u16; (used as usize).div_ceil(size_of::<u16>())];
        if EvtRender(
            0,
            event,
            EvtRenderEventXml,
            size_of_val(buffer.as_slice()) as u32,
            buffer.as_mut_ptr().cast(),
            &mut used,
            &mut properties,
        ) == 0
        {
            return String::new();
        }
        let end = buffer
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(buffer.len());
        String::from_utf16_lossy(&buffer[..end])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_that_never_was_has_no_note() {
        // No process has this number.
        assert!(newest_fault(&[u32::MAX]).is_none());
    }

    #[test]
    fn the_query_asks_for_recent_notes_of_faults() {
        let query = query();
        assert!(query.contains("'Application Error'") && query.contains("EventID=1000"));
        assert!(query.contains(&FAULT_EVENT_MAX_AGE_MS.to_string()));
    }
}
