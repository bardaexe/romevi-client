// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! PS4 and PS5 pads as Xbox pads, for every project, with no Steam Input or DS4Windows.
//!
//! The launcher carries an `xinput1_4.dll` of its own (built from `pad-bridge/`, inside
//! romevi.exe). Windows looks for a program's DLLs in the program's own folder first,
//! so with this file beside a project's program the game's XInput calls come here: Xbox
//! pads go on to the system's XInput, and DualShock 4, DualSense and DualSense Edge pads,
//! read from HID over USB or Bluetooth, fill the free slots with their sticks, triggers and
//! rumble.
//!
//! Off by default: the player turns it on in Settings. While on, it is put back before
//! every Play, so a project's update or rebuild that clears its folder does not lose it.
//! It only goes beside x64 programs inside the launcher's own folder (never a program the
//! player picked elsewhere), and every folder it went to is listed in
//! `pad-bridge-folders.txt`, so turning it off or removing a project takes it away again.
//! A different `xinput1_4.dll` that a project ships is never replaced or removed.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

/// The bridge, empty on systems without one.
const DLL: &[u8] = include_bytes!(env!("PAD_BRIDGE_DLL"));
/// The name Windows looks for beside the program.
pub const FILE: &str = "xinput1_4.dll";
/// Inside the bridge (pad-bridge/src/lib.rs): a file without it is not the launcher's.
const MARKER: &[u8] = b"ROMEVI-PAD-BRIDGE/";
/// The marker of the bridges launchers put beside programs before the rename to ROME VI:
/// still the launcher's, so they are updated and removed like the new one.
const LEGACY_MARKER: &[u8] = b"LEONIDAMP-PAD-BRIDGE/";
/// In the workspace: the folders the bridge was put in, one per line.
const LIST: &str = "pad-bridge-folders.txt";
/// IMAGE_FILE_MACHINE_AMD64: the only programs the bridge can load into.
const X64: u16 = 0x8664;
/// The bytes of a program read for its header.
const HEADER_READ_BYTES: usize = 4096;
// Offsets in a PE file, from Microsoft's PE/COFF specification.
/// Where the DOS header keeps the PE signature's offset (`e_lfanew`).
const PE_SIGNATURE_POINTER: usize = 0x3C;
/// The PE signature's length (`PE\0\0`); the COFF header's machine field follows it.
const PE_SIGNATURE_BYTES: usize = 4;

static ON: AtomicBool = AtomicBool::new(false);

/// The player's setting, applied at the next Play.
pub fn configure(on: bool) {
    ON.store(on, Ordering::Relaxed);
}

/// Whether this launcher carries a bridge (Windows builds).
pub fn available() -> bool {
    !DLL.is_empty()
}

fn ours(bytes: &[u8]) -> bool {
    [MARKER, LEGACY_MARKER]
        .iter()
        .any(|marker| bytes.windows(marker.len()).any(|window| window == *marker))
}

/// The machine a Windows program is built for (its PE header), `None` if it is not one.
fn machine(program: &Path) -> Option<u16> {
    use std::io::Read;
    let mut head = [0u8; HEADER_READ_BYTES];
    let mut file = std::fs::File::open(program).ok()?;
    let len = file.read(&mut head).ok()?;
    machine_of(&head[..len])
}

fn machine_of(head: &[u8]) -> Option<u16> {
    if head.get(..2)? != b"MZ" {
        return None;
    }
    let signature = u32::from_le_bytes(
        head.get(PE_SIGNATURE_POINTER..PE_SIGNATURE_POINTER + std::mem::size_of::<u32>())?
            .try_into()
            .ok()?,
    ) as usize;
    if head.get(signature..signature + PE_SIGNATURE_BYTES)? != b"PE\0\0" {
        return None;
    }
    let machine = signature + PE_SIGNATURE_BYTES;
    Some(u16::from_le_bytes(
        head.get(machine..machine + std::mem::size_of::<u16>())?
            .try_into()
            .ok()?,
    ))
}

/// Puts the bridge beside `program` when the setting is on, or takes it away when it is
/// off. Returns a line for the Play log when something changed or could not be done. Never
/// an error: a game without the bridge still starts.
pub fn prepare(program: &Path, workspace: &Path) -> Option<String> {
    prepare_with(program, workspace, ON.load(Ordering::Relaxed), DLL)
}

fn prepare_with(program: &Path, workspace: &Path, on: bool, dll: &[u8]) -> Option<String> {
    if dll.is_empty() {
        return None;
    }
    let dir = program.parent()?;
    if !on {
        return remove(dir).then(|| {
            "PS4/PS5 controllers: the bridge is off; removed it from the program's folder.".into()
        });
    }
    // A program the player picked elsewhere (a Steam or Program Files install) is not the
    // launcher's to change.
    if !dir.starts_with(workspace) {
        return Some(
            "PS4/PS5 controllers: this program is outside the launcher's folder, so the controller bridge is not put beside it.".into(),
        );
    }
    if machine(program) != Some(X64) {
        remove(dir);
        return Some(
            "PS4/PS5 controllers: this program is not a 64-bit x86 program, so the controller bridge is not used.".into(),
        );
    }
    let path = dir.join(FILE);
    let existing = std::fs::read(&path).ok();
    if let Some(bytes) = &existing {
        if !ours(bytes) {
            return Some(format!(
                "PS4/PS5 controllers: this program already has its own {FILE}, so it is left as it is and the launcher's controller bridge is not used."
            ));
        }
    }
    if existing.as_deref() == Some(dll) {
        return None;
    }
    // Written beside it first, so a program never finds half a DLL.
    let partial = dir.join(format!("{FILE}.romevi-new"));
    let written = std::fs::write(&partial, dll).and_then(|_| std::fs::rename(&partial, &path));
    Some(match written {
        Ok(()) => {
            remember(workspace, dir);
            "PS4/PS5 controllers: put the launcher's controller bridge beside the program; DualShock 4 and DualSense pads play as Xbox pads.".into()
        }
        Err(error) => {
            let _ = std::fs::remove_file(&partial);
            format!("PS4/PS5 controllers: could not put the bridge beside the program ({error}). PS pads only work if the game reads them itself.")
        }
    })
}

/// Removes the launcher's bridge from `dir`, never another `xinput1_4.dll`. True if one went.
fn remove(dir: &Path) -> bool {
    let path = dir.join(FILE);
    match std::fs::read(&path) {
        Ok(bytes) if ours(&bytes) => std::fs::remove_file(&path).is_ok(),
        _ => false,
    }
}

fn folders(workspace: &Path) -> Vec<PathBuf> {
    std::fs::read_to_string(workspace.join(LIST))
        .unwrap_or_default()
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(PathBuf::from)
        .collect()
}

fn write_folders(workspace: &Path, list: &[PathBuf]) {
    let path = workspace.join(LIST);
    if list.is_empty() {
        let _ = std::fs::remove_file(path);
        return;
    }
    let text: String = list
        .iter()
        .map(|dir| format!("{}\n", dir.display()))
        .collect();
    let _ = std::fs::write(path, text);
}

fn remember(workspace: &Path, dir: &Path) {
    let mut list = folders(workspace);
    if !list.iter().any(|known| known == dir) {
        list.push(dir.to_path_buf());
        write_folders(workspace, &list);
    }
}

/// Takes the bridge away from every folder it was put in under one of `roots` (a project
/// being removed), or from all of them with no roots (the setting turned off).
/// Returns how many copies went.
pub fn remove_placed(workspace: &Path, roots: &[PathBuf]) -> usize {
    let mut removed = 0;
    let mut kept = Vec::new();
    for dir in folders(workspace) {
        if roots.is_empty() || roots.iter().any(|root| dir.starts_with(root)) {
            if remove(&dir) {
                removed += 1;
            }
        } else {
            kept.push(dir);
        }
    }
    write_folders(workspace, &kept);
    removed
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A workspace with one project's program in it, built for `machine`.
    fn workspace(name: &str, machine: u16) -> (PathBuf, PathBuf) {
        let root =
            std::env::temp_dir().join(format!("romevi-pad-bridge-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("target").join("project");
        std::fs::create_dir_all(&dir).unwrap();
        let program = dir.join("victory.exe");
        std::fs::write(&program, pe(machine)).unwrap();
        (root, program)
    }

    fn pe(machine: u16) -> Vec<u8> {
        let mut head = vec![0u8; 0x100];
        head[..2].copy_from_slice(b"MZ");
        head[0x3C..0x40].copy_from_slice(&0x80u32.to_le_bytes());
        head[0x80..0x84].copy_from_slice(b"PE\0\0");
        head[0x84..0x86].copy_from_slice(&machine.to_le_bytes());
        head
    }

    const BRIDGE: &[u8] = b"MZ...ROMEVI-PAD-BRIDGE/1...";

    #[test]
    fn reads_the_machine_from_the_pe_header() {
        assert_eq!(machine_of(&pe(X64)), Some(X64));
        assert_eq!(machine_of(&pe(0x014C)), Some(0x014C));
        assert_eq!(machine_of(b"MZ"), None);
        assert_eq!(machine_of(b"not a program"), None);
    }

    #[test]
    fn puts_the_bridge_and_keeps_it_current() {
        let (root, program) = workspace("put", X64);
        let dir = program.parent().unwrap();
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), BRIDGE);
        assert_eq!(folders(&root), [dir.to_path_buf()]);
        // The same file: nothing to say.
        assert_eq!(prepare_with(&program, &root, true, BRIDGE), None);
        // An older bridge is replaced.
        let newer = b"MZ...ROMEVI-PAD-BRIDGE/2...";
        assert!(prepare_with(&program, &root, true, newer).is_some());
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), newer);
        // A bridge put there before the rename to ROME VI is the launcher's too.
        std::fs::write(dir.join(FILE), b"MZ...LEONIDAMP-PAD-BRIDGE/1...").unwrap();
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert_eq!(std::fs::read(dir.join(FILE)).unwrap(), BRIDGE);
        assert!(!dir.join(format!("{FILE}.romevi-new")).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn off_by_default_and_off_removes_it() {
        assert!(!ON.load(Ordering::Relaxed));
        let (root, program) = workspace("off", X64);
        assert_eq!(prepare_with(&program, &root, false, BRIDGE), None);
        prepare_with(&program, &root, true, BRIDGE);
        assert!(prepare_with(&program, &root, false, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn only_x64_programs_inside_the_workspace() {
        let (root, program) = workspace("arch", 0x014C);
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::write(&program, pe(0xAA64)).unwrap();
        prepare_with(&program, &root, true, BRIDGE);
        assert!(!program.with_file_name(FILE).exists());
        // A program outside the workspace is never written beside.
        std::fs::write(&program, pe(X64)).unwrap();
        let elsewhere = root.join("target");
        assert!(prepare_with(&program, &elsewhere.join("other"), true, BRIDGE).is_some());
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_project_s_own_xinput_is_left_alone() {
        let (root, program) = workspace("own", X64);
        let path = program.with_file_name(FILE);
        std::fs::write(&path, b"MZ someone else's").unwrap();
        assert!(prepare_with(&program, &root, true, BRIDGE).is_some());
        assert_eq!(prepare_with(&program, &root, false, BRIDGE), None);
        assert_eq!(remove_placed(&root, &[]), 0);
        assert_eq!(std::fs::read(&path).unwrap(), b"MZ someone else's");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn removes_it_from_every_folder_or_one_project_s() {
        let (root, first) = workspace("sweep", X64);
        let second_dir = root.join("repos").join("other");
        std::fs::create_dir_all(&second_dir).unwrap();
        let second = second_dir.join("game.exe");
        std::fs::write(&second, pe(X64)).unwrap();
        prepare_with(&first, &root, true, BRIDGE);
        prepare_with(&second, &root, true, BRIDGE);
        assert_eq!(folders(&root).len(), 2);
        // Removing one project leaves the other.
        assert_eq!(remove_placed(&root, &[root.join("repos").join("other")]), 1);
        assert!(!second.with_file_name(FILE).exists());
        assert!(first.with_file_name(FILE).exists());
        // Turning the setting off clears the rest.
        assert_eq!(remove_placed(&root, &[]), 1);
        assert!(!first.with_file_name(FILE).exists());
        assert!(!root.join(LIST).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn no_bridge_changes_nothing() {
        let (root, program) = workspace("none", X64);
        assert_eq!(prepare_with(&program, &root, true, b""), None);
        assert!(!program.with_file_name(FILE).exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn a_windows_launcher_carries_a_marked_bridge() {
        if cfg!(windows) {
            assert!(available());
            assert!(ours(DLL));
        }
    }
}
