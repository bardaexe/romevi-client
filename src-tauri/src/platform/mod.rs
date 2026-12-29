// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What differs between the systems the launcher runs on: hiding consoles,
//! finding the tools on a GUI's short `PATH`, opening links and folders,
//! ending programs, reading free space, and finding the game on other drives
//! or volumes.
//!
//! Everything the rest of the launcher calls lives here, so no other module
//! needs a `#[cfg]` for these jobs. Each system's own code is in its file:
//! `windows.rs`, `macos.rs` and `linux.rs` (Linux and the other Unix desktops).
//!
//! - [`antimalware`]: the mark on files from the internet, and the installed virus scanner.
//! - [`audio`]: the microphones and speakers Settings › Voice offers.
//! - [`build_tools`]: Git's certificates and Visual Studio's build tools.
//! - [`fault_event`]: Windows' own note of a program that faulted.
//! - [`files`]: links, free space, where games are found, program kinds.
//! - [`gpu`]: the graphics card and the per-program GPU choice.
//! - [`ipc`]: the game's private pipe and Discord's IPC.
//! - [`network`]: this PC's own connection.
//! - [`process`]: starting, watching and stopping programs; the tools' `PATH`.
//! - [`shell`]: opening links and folders, the registry, local time.
//! - [`signature`]: who signed a file.
//! - [`window`]: the in-game bar's window helpers, the primary screen.

pub(crate) mod antimalware;
pub(crate) mod audio;
pub(crate) mod build_tools;
pub(crate) mod fault_event;
pub(crate) mod files;
pub(crate) mod gpu;
pub(crate) mod ipc;
pub(crate) mod network;
pub(crate) mod process;
pub(crate) mod shell;
pub(crate) mod signature;
pub(crate) mod window;

pub(crate) use antimalware::*;
pub(crate) use audio::*;
pub(crate) use build_tools::*;
pub(crate) use fault_event::*;
pub(crate) use files::*;
pub(crate) use gpu::*;
pub(crate) use ipc::*;
pub(crate) use network::*;
pub(crate) use process::*;
pub(crate) use shell::*;
pub(crate) use signature::*;
pub(crate) use window::*;

#[cfg(windows)]
mod d3d12;
#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(windows)]
mod windows_bar;

#[cfg(windows)]
pub(crate) use windows::is_reparse_point;

// The in-game bar (ingame_bar.rs): Windows only. Elsewhere the bar does not open, and these
// answer as if nothing were there.
#[cfg(windows)]
pub(crate) use windows_bar::{
    hide_bar, in_front, is_front, keep_unfocused, show_bar, tree_in_front, Hotkey,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn discord_sockets_are_looked_for_in_the_runtime_and_temporary_folders() {
        let env = |key: &str| match key {
            "XDG_RUNTIME_DIR" => Some("/run/user/1000".into()),
            "TMPDIR" => Some("".into()),
            _ => None,
        };
        let dirs = discord_ipc_dirs(env);
        assert_eq!(dirs[0], PathBuf::from("/run/user/1000"));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/app/com.discordapp.Discord")));
        assert!(dirs.contains(&PathBuf::from("/run/user/1000/snap.discord")));
        assert!(dirs.contains(&PathBuf::from("/tmp")));
        // An empty TMPDIR is no folder.
        assert!(!dirs.contains(&PathBuf::from("")));
    }

    #[test]
    fn requires_elevation_is_told_apart_on_windows_only() {
        // os error 740: a program whose manifest asks for administrator rights (#316).
        /// Windows' `ERROR_ACCESS_DENIED`.
        const ERROR_ACCESS_DENIED: i32 = 5;
        let elevation = std::io::Error::from_raw_os_error(super::process::ERROR_ELEVATION_REQUIRED);
        assert_eq!(needs_elevation(&elevation), cfg!(windows));
        let other = std::io::Error::from_raw_os_error(ERROR_ACCESS_DENIED);
        assert!(!needs_elevation(&other));
    }

    #[test]
    fn a_process_tree_follows_parents_once() {
        let processes = [(10, 1), (11, 10), (12, 11), (13, 1), (14, 12), (10, 14)];
        assert_eq!(process_tree(10, &processes), vec![10, 11, 12, 14]);
        assert_eq!(process_tree(99, &processes), vec![99]);
    }

    #[test]
    fn linux_peaks_and_parents_are_read_from_proc() {
        let status = "Name:\tvictory\nVmPeak:\t 9000 kB\nVmHWM:\t  4194304 kB\nVmRSS:\t 100 kB\n";
        assert_eq!(vm_hwm_bytes(status), Some(4 << 30));
        assert_eq!(vm_hwm_bytes("Name:\tzombie\n"), None);
        assert_eq!(
            stat_parent("1234 (my game (x)) S 999 1234 1234 0"),
            Some(999)
        );
        assert_eq!(stat_parent("garbage"), None);
    }

    #[test]
    fn gpu_memory_is_summed_over_the_games_processes() {
        let instances = [
            ("pid_100_luid_0x0_0x1_phys_0".to_string(), 3u64 << 30),
            ("pid_100_luid_0x0_0x2_phys_0".to_string(), 1 << 20),
            ("pid_101_luid_0x0_0x1_phys_0".to_string(), 1 << 30),
            ("pid_1000_luid_0x0_0x1_phys_0".to_string(), 7 << 30),
            ("_Total".to_string(), 99),
        ];
        assert_eq!(
            gpu_memory_of(&[100, 101], &instances),
            Some((4 << 30) + (1 << 20))
        );
        assert_eq!(gpu_memory_of(&[5], &instances), None);
        let mut peak = ProcessPeak {
            ram_bytes: Some(5),
            vram_bytes: None,
        };
        peak.merge(ProcessPeak {
            ram_bytes: Some(3),
            vram_bytes: Some(8),
        });
        assert_eq!(
            peak,
            ProcessPeak {
                ram_bytes: Some(5),
                vram_bytes: Some(8)
            }
        );
    }

    #[test]
    fn this_process_can_be_sampled() {
        let mut probe = ProcessProbe::new(std::process::id());
        probe.sample();
        if cfg!(target_os = "macos") {
            assert_eq!(probe.peak(), ProcessPeak::default());
        } else {
            assert!(probe.peak().ram_bytes.is_some_and(|bytes| bytes > 0));
        }
    }

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "romevi-platform-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn binaries_are_recognised_by_their_first_bytes() {
        let dir = temp("kind");
        let windows_program = dir.join("a.exe");
        std::fs::write(&windows_program, b"MZ\x90\x00rest").unwrap();
        assert_eq!(binary_kind(&windows_program), Binary::Windows);
        let macho = dir.join("a");
        std::fs::write(&macho, [0xcf, 0xfa, 0xed, 0xfe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&macho), Binary::Native);
        let fat = dir.join("b");
        std::fs::write(&fat, [0xca, 0xfe, 0xba, 0xbe, 0, 0, 0, 0]).unwrap();
        assert_eq!(binary_kind(&fat), Binary::Native);
        let script = dir.join("c.sh");
        std::fs::write(&script, b"#!/bin/sh\n").unwrap();
        assert_eq!(binary_kind(&script), Binary::Script);
        let other = dir.join("d.txt");
        std::fs::write(&other, b"hello").unwrap();
        assert_eq!(binary_kind(&other), Binary::Unknown);
        assert_eq!(binary_kind(&dir.join("missing")), Binary::Unknown);
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_bundle_runs_the_program_inside_it() {
        let dir = temp("bundle");
        let app = dir.join("Game.app");
        let macos = app.join("Contents").join("MacOS");
        std::fs::create_dir_all(&macos).unwrap();
        std::fs::write(macos.join("game"), b"x").unwrap();
        let (program, cwd) = program_for(&app);
        assert_eq!(program, macos.join("game"));
        assert_eq!(cwd, Some(macos));
        let plain = dir.join("victory");
        std::fs::write(&plain, b"x").unwrap();
        assert_eq!(program_for(&plain), (plain.clone(), Some(dir.clone())));
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn the_exe_suffix_follows_the_system() {
        let name = exe_name("victory");
        if cfg!(windows) {
            assert_eq!(name, "victory.exe");
        } else {
            assert_eq!(name, "victory");
        }
    }
}
