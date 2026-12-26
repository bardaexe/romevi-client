// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! This PC's own connection, as Windows sees it.

/// `NL_NETWORK_CONNECTIVITY_LEVEL_HINT`: no network, or one that does not reach the internet.
/// The other levels reach it, or Windows does not know.
const LEVEL_NONE: i32 = 1;
const LEVEL_LOCAL_ACCESS: i32 = 2;

/// `NL_NETWORK_CONNECTIVITY_HINT`.
#[repr(C)]
#[derive(Default)]
struct ConnectivityHint {
    level: i32,
    cost: i32,
    approaching_data_limit: u8,
    over_data_limit: u8,
    roaming: u8,
}

/// `GetNetworkConnectivityHint`: 0 (`NO_ERROR`) when `hint` was filled.
type ConnectivityHintOf = unsafe extern "system" fn(hint: *mut ConnectivityHint) -> u32;

/// Whether a level Windows gave means no internet.
fn no_internet(level: i32) -> bool {
    matches!(level, LEVEL_NONE | LEVEL_LOCAL_ACCESS)
}

/// Whether Windows knows this PC has no internet. Nothing is sent: Windows is asked what it
/// already knows. The function is looked up, as Windows 10 before 2004 does not have it.
pub(crate) fn offline() -> bool {
    use windows_sys::core::{s, w};
    use windows_sys::Win32::System::LibraryLoader::{
        GetProcAddress, LoadLibraryExW, LOAD_LIBRARY_SEARCH_SYSTEM32,
    };
    let mut hint = ConnectivityHint::default();
    // SAFETY: a system library that stays loaded; the function has this signature wherever it
    // exists, and fills a hint of this layout that lives for the call.
    let filled = unsafe {
        let library = LoadLibraryExW(
            w!("iphlpapi.dll"),
            std::ptr::null_mut(),
            LOAD_LIBRARY_SEARCH_SYSTEM32,
        );
        if library.is_null() {
            return false;
        }
        let Some(function) = GetProcAddress(library, s!("GetNetworkConnectivityHint")) else {
            return false;
        };
        let ask: ConnectivityHintOf = std::mem::transmute(function);
        ask(&mut hint) == 0
    };
    filled && no_internet(hint.level)
}

/// The devices in Windows' neighbour table (ARP), but those it found gone.
pub(crate) fn neighbours() -> Vec<std::net::Ipv4Addr> {
    use windows_sys::Win32::NetworkManagement::IpHelper::{
        FreeMibTable, GetIpNetTable2, MIB_IPNET_TABLE2,
    };
    use windows_sys::Win32::Networking::WinSock::{
        NlnsIncomplete, NlnsReachable, NlnsUnreachable, AF_INET,
    };
    let mut table: *mut MIB_IPNET_TABLE2 = std::ptr::null_mut();
    let mut found = Vec::new();
    // SAFETY: Windows fills `table` with `NumEntries` rows that live until FreeMibTable, called
    // once; the rows asked for are IPv4 ones, whose addresses are read as such.
    unsafe {
        if GetIpNetTable2(AF_INET, &mut table) != 0 || table.is_null() {
            return Vec::new();
        }
        let rows = std::ptr::addr_of!((*table).Table).cast();
        let rows: &[windows_sys::Win32::NetworkManagement::IpHelper::MIB_IPNET_ROW2] =
            std::slice::from_raw_parts(rows, (*table).NumEntries as usize);
        for row in rows {
            if row.State != NlnsUnreachable && row.State != NlnsIncomplete {
                let address = u32::from_be(row.Address.Ipv4.sin_addr.S_un.S_addr);
                found.push((row.State != NlnsReachable, address));
            }
        }
        FreeMibTable(table.cast());
    }
    found.sort_by_key(|(old, _)| *old);
    let address = |(_, address): (bool, u32)| std::net::Ipv4Addr::from(address);
    found.into_iter().map(address).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_no_network_and_a_local_one_are_no_internet() {
        // Unknown, none, local access, internet, constrained internet, hidden.
        let levels = [0, 1, 2, 3, 4, 5].map(no_internet);
        assert_eq!(levels, [false, true, true, false, false, false]);
    }

    #[test]
    fn windows_can_be_asked() {
        // What it says depends on the PC; the call itself must be sound.
        let _ = offline();
        assert_eq!(std::mem::size_of::<ConnectivityHint>(), 12);
    }
}
