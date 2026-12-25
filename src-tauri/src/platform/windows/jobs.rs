// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The Windows job a program is in, by what its owner made it do.

/// The most processes read of a job, and how many words lie before their ids (two counts of 32 bits).
const MOST_IN_A_JOB: usize = 1024;
const JOB_COUNTS: usize = 1;

/// Whether this process is in a job with process `game` that ends everything in it once closed.
pub(crate) fn ends_with(game: u32) -> bool {
    use windows_sys::Win32::System::JobObjects::{
        IsProcessInJob, JobObjectBasicProcessIdList, JobObjectExtendedLimitInformation,
        QueryInformationJobObject, JOBOBJECT_EXTENDED_LIMIT_INFORMATION,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;
    let none = std::ptr::null_mut();
    let mut inside = 0;
    let mut ids = vec![0usize; JOB_COUNTS + MOST_IN_A_JOB];
    // SAFETY: this process's own handle and job, plain data whose empty value is all zero, and
    // places of the sizes said.
    let (told, flags) = unsafe {
        let mut limits: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
        let told = IsProcessInJob(GetCurrentProcess(), none, &mut inside) != 0
            && inside != 0
            && QueryInformationJobObject(
                none,
                JobObjectExtendedLimitInformation,
                (&raw mut limits).cast(),
                size_of_val(&limits) as u32,
                none.cast(),
            ) != 0
            && QueryInformationJobObject(
                none,
                JobObjectBasicProcessIdList,
                ids.as_mut_ptr().cast(),
                size_of_val(ids.as_slice()) as u32,
                none.cast(),
            ) != 0;
        (told, limits.BasicLimitInformation.LimitFlags)
    };
    told && goes_with(flags, &ids, game)
}

/// [`ends_with`] by a job's limits and its list of processes as Windows gives it.
fn goes_with(flags: u32, ids: &[usize], game: u32) -> bool {
    use windows_sys::Win32::System::JobObjects::JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
    let count = ids[0] >> u32::BITS;
    flags & JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE != 0
        && ids
            .iter()
            .skip(JOB_COUNTS)
            .take(count)
            .any(|id| *id as u32 == game)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_job_that_ends_all_and_holds_the_game_takes_the_launcher_along() {
        /// JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE, and one that ends nothing (a priority).
        const ENDS_ALL: u32 = 0x2000;
        const OTHER: u32 = 0x20;
        let two = [2 << 32 | 2, 40, 41, 42];
        assert!(goes_with(ENDS_ALL, &two, 41));
        assert!(!goes_with(ENDS_ALL, &two, 42), "past the end of the list");
        assert!(!goes_with(OTHER, &two, 41), "its launcher only follows it");
        // Whatever runs this test, no process has this number.
        assert!(!ends_with(u32::MAX));
    }
}
