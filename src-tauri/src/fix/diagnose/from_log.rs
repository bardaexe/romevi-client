// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Known problems read from a game's log after it stopped: crashes, a lost graphics device,
//! missing files, and what each means.

use crate::fix::diagnose::amd_compiler_frame;
use crate::fix::diagnose::cached_image_refused;
use crate::fix::diagnose::exception_code;
use crate::fix::diagnose::exception_meaning;
use crate::fix::diagnose::exit_code_finding;
use crate::fix::diagnose::fix_agility;
use crate::fix::diagnose::is_stall_line;
use crate::fix::diagnose::larp_crash;
use crate::fix::diagnose::larp_crash_offset;
use crate::fix::diagnose::missing_title_dlls;
use crate::fix::diagnose::stall_before_watchdog;
use crate::fix::diagnose::title_window_refused;
use crate::fix::diagnose::CommitFix;
use crate::fix::diagnose::Finding;
use crate::fix::diagnose::LogContext;
use crate::fix::diagnose::DEVICE_REMOVED_TOKENS;
use crate::fix::diagnose::FIX_AGILITY;
use crate::fix::diagnose::FIX_CACHE;
use crate::fix::diagnose::FIX_COMMIT_MEMORY;
use crate::fix::diagnose::FIX_DRIVER_PAGE;
use crate::fix::diagnose::FIX_GAME_FILES;
use crate::fix::diagnose::FIX_GRAPHICS_DEVICE;
use crate::fix::diagnose::FIX_GRAPHICS_MEMORY;
use crate::fix::diagnose::FIX_IMAGE_CACHE;
use crate::fix::diagnose::FIX_PERMISSIONS;
use crate::fix::diagnose::FIX_QUARANTINE;
use crate::fix::diagnose::LOG_AGILITY_RUNTIME;
use crate::fix::diagnose::LOG_AMD_COMPILER;
use crate::fix::diagnose::LOG_CACHE_REJECTED;
use crate::fix::diagnose::LOG_COMMIT_MEMORY;
use crate::fix::diagnose::LOG_DEVICE_REMOVED;
use crate::fix::diagnose::LOG_GAME_PROGRAM_NOT_FOUND;
use crate::fix::diagnose::LOG_IMAGE_LOAD;
use crate::fix::diagnose::LOG_LARP_CRASH;
use crate::fix::diagnose::LOG_LARP_STALL;
use crate::fix::diagnose::LOG_LARP_WATER_TARGET;
use crate::fix::diagnose::LOG_MACOS_BLOCKED;
use crate::fix::diagnose::LOG_MALFORMED_IMAGE;
use crate::fix::diagnose::LOG_NVIDIA_SHADER_HEAP;
use crate::fix::diagnose::LOG_OUT_OF_MEMORY;
use crate::fix::diagnose::LOG_OWN_LAUNCHER;
use crate::fix::diagnose::LOG_PERMISSIONS;
use crate::fix::diagnose::LOG_SHADER_MODEL;
use crate::fix::diagnose::LOG_TITLE_DLLS;
use crate::fix::diagnose::LOG_UNHANDLED_EXCEPTION;
use crate::fix::diagnose::LOG_XMEM_RESERVE;
use crate::fix::diagnose::UNHANDLED_EXCEPTION_TOKENS;
use crate::fix::diagnose::WATCHDOG_OFFSET;
use std::path::Path;
/// Problems the game's own output shows, read after it stopped.
#[cfg(test)]
pub(crate) fn from_log<S: AsRef<str>>(lines: &[S]) -> Vec<Finding> {
    from_log_in(lines, LogContext::default())
}

/// [`from_log`] for a start the launcher knows more about.
pub(crate) fn from_log_in<S: AsRef<str>>(lines: &[S], context: LogContext) -> Vec<Finding> {
    from_log_ids_in(lines, context)
        .into_iter()
        .map(|(_, finding)| finding)
        .collect()
}

/// [`from_log`], each finding with its `LOG_*` id.
pub(crate) fn from_log_ids<S: AsRef<str>>(lines: &[S]) -> Vec<(&'static str, Finding)> {
    from_log_ids_in(lines, LogContext::default())
}

/// [`from_log_in`], each finding with its `LOG_*` id.
pub(crate) fn from_log_ids_in<S: AsRef<str>>(
    lines: &[S],
    context: LogContext,
) -> Vec<(&'static str, Finding)> {
    let has = |needles: &[&str]| {
        lines
            .iter()
            .any(|line| needles.iter().any(|needle| line.as_ref().contains(needle)))
    };
    let mut found = Vec::new();
    // "root signature refused" and "Unsupported bit-flag set" come from a D3D12 root
    // signature that asks for flags only the Agility SDK runtime knows, so the game
    // is running on the inbox runtime.
    if cfg!(windows)
        && has(&[
            "Agility SDK runtime missing",
            "0x887E0003",
            "0x887A002D",
            "root signature refused",
            "Unsupported bit-flag set",
        ])
    {
        let finding = if context.agility_in_place {
            // #344: the files were copied and checked before this start and the program asks
            // for them, yet the root signature was still refused. What is left is the video
            // driver (shader model 6.6 heaps) or a Windows too old to load the SDK.
            Finding {
                title: "The game still could not use the D3D12 features it needs.".to_string(),
                detail: "The D3D12 Agility SDK files beside the program are in place and checked, so copying them again does not help. The video driver (or an old Windows 10) refused a feature the game asks for: shader model 6.6 resource heaps. The maker's driver page is opened: install the newest driver it offers, run Windows Update, then Play again.".to_string(),
                fix: Some(FIX_DRIVER_PAGE),
                heavy: true,
                data: None,
                advice: None,
            }
        } else {
            Finding {
                title: "The game could not load the D3D12 Agility SDK.".to_string(),
                detail: "Fix and verify installs and checks the files the project needs, then Play again after it passes.".to_string(),
                fix: Some(FIX_AGILITY),
                heavy: false,
                data: None,
                advice: None,
            }
        };
        found.push((LOG_AGILITY_RUNTIME, finding));
    }
    // Shader model 6.6 needs D3D12 features the Windows 10 inbox runtime may not have. The
    // Agility SDK carries them, so the same fix applies on Windows 10 as on Windows 11.
    if has(&[
        "shader model 6.6 is not supported",
        "shader model 6.6 not supported",
        "shader model 6.6 unsupported",
        "SM 6.6 is not supported",
    ]) {
        found.push((LOG_SHADER_MODEL, Finding {
            title: "This PC's D3D12 runtime does not support shader model 6.6.".to_string(),
            detail: "On Windows 10 the inbox Direct3D 12 runtime may be too old. Fix and verify installs the D3D12 Agility SDK beside the program, which provides shader model 6.6; the program must load it (its build must export D3D12SDKVersion and D3D12SDKPath). The GPU driver must support shader model 6.6 too: update it if Fix and verify still reports this.".to_string(),
            fix: Some(FIX_AGILITY),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // The game's loader cannot read its program: the file is damaged or is not the game.
    if has(&["malformed image"]) {
        found.push((LOG_MALFORMED_IMAGE, Finding {
            title: "The game's program could not be loaded (malformed image).".to_string(),
            detail: "The game's loader found a file it could not read as a program. Copy the game files again from your own copy into the game folder, then press Play. A file of another kind under the game's name also causes this.".to_string(),
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // The build was given the game's program and could not open it (#320: vesper's
    // "Error: reading …\game_scarlett_master.exe", caused by "cannot find the file", os
    // error 2, or the path, os error 3). The code is the same in every language of Windows.
    let reads_game = lines.iter().any(|line| {
        let line = line.as_ref().to_ascii_lowercase();
        line.contains("reading") && line.contains(crate::gamefiles::EXE_NAME)
    });
    if reads_game && has(&["(os error 2)", "(os error 3)"]) {
        found.push((LOG_GAME_PROGRAM_NOT_FOUND, Finding {
            title: msg_str!("The build could not find the game's program.").to_string(),
            detail: msg_str!("It was started with game_scarlett_master.exe from the game folder chosen in Settings, and Windows answered that the file is not there. Choose the folder that holds game_scarlett_master.exe (your own copy of the game files) and check that its drive is connected, or press Fix and verify to search the drives for it. Then press Play.").to_string(),
            fix: Some(FIX_GAME_FILES),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // KLBF Lab (v26.11.9 on) refuses a `run` its own launcher did not start, by its author's
    // choice. The launcher respects that and does not start it as its own launcher would.
    if has(&["starts only from its own launcher"]) {
        found.push((LOG_OWN_LAUNCHER, Finding {
            title: "This build starts only from its own launcher.".to_string(),
            detail: "Its author made it refuse other launchers, so ROME VI can build it and prepare its shaders but cannot start the game. Start it from the launcher that comes with it (for KLBF Lab: KLBF Lab.exe from its release, or play.ps1 in its folder).".to_string(),
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // VIctory-NVIDIA v2026.11.29.01 reserves the title's memory under a 2^37 cap
    // (crates/victory-hle/src/modules/xmem.rs, TITLE_TOP_BITS) that runs out on some PCs: the
    // reservation is refused with Windows error 8 and the title stops on 0x80000003 at the start
    // (upstream issues #2081, #2112, #2141, #2150, #2167; PR #2133 fixes it). RAM and the page
    // file are fine there, and the release before starts. The Windows text is in the player's
    // language, so the English token and the error number are matched.
    // The same window also fills up while playing: Series X with DLSS upscaling asks the most of
    // it, and a later allocation is refused (`XMemVirtualAlloc refused`, a 0x80000003 stop) or
    // its commit fails (`committing virtual memory failed`, a C++ exception 0xe06d7363). Series
    // S, or DLSS off, leaves room. Told apart from the start by frames having been shown.
    // Other forks log the same lines, and the log does not say which project ran, so the text
    // names no project.
    let xmem = lines.iter().any(|line| title_window_refused(line.as_ref()));
    if xmem {
        let playing = has(&["frame presented", "victory_gpu::frame_times"]);
        let (title, detail) = if playing {
            (
                msg_str!("The game ran out of the memory range this build keeps for it."),
                msg_str!("It is not your RAM or page file: this build keeps the game's memory in an address range that can fill up while playing, soonest on Series X with DLSS on. Until a release fixes it, set Console profile to Series S in the project's graphics settings, or turn DLSS off in the game's F1 menu, or use Restore previous build on the project."),
            )
        } else {
            (
                msg_str!("This build could not reserve the game's memory at the start."),
                msg_str!("It is not your RAM or page file: this build reserves the game's memory in an address range that runs out on some PCs. Use Restore previous build on the project (an earlier release may start), or update when a newer one is out."),
            )
        };
        found.push((
            LOG_XMEM_RESERVE,
            Finding {
                title: title.to_string(),
                detail: detail.to_string(),
                fix: None,
                heavy: false,
                data: None,
                advice: None,
            },
        ));
    }
    // VIctory-NVIDIA's memory guard puts a driver compile off when it would leave Windows'
    // commit (RAM and page file together) under its floor, and the driver refuses one with
    // 0x8007000E when there is none: then the PC is short, not the card, and the refused
    // pipelines stay unmade, their draws missing (freezes, a black picture).
    // The guard's line alone is a compile put off and made later; with a refusal, or an
    // allocation that found no commit left (the runtime's abort), the PC ran short.
    let refused = has(&["out of memory", "0x8007000E", "0x8007000e"]);
    let commit =
        has(&["left to commit"]) || refused && has(&["the commit left would fall under its floor"]);
    let device_removed = has(DEVICE_REMOVED_TOKENS);
    // The game's own crash reporter prints this when its code stops on an exception before
    // or while the title starts: VIctory and its forks as `VIctory:`, Leonida Continued as
    // `Leonida:` (its loader's crash.rs; #318, #332 stopped on 0x80000003 unnamed). The usual
    // cause is an experimental switch, but not when the reservation above is why, and not
    // when memory ran out or the graphics device went away first: the exception follows
    // from that, and clearing the switches does not help (#329).
    // larp's crash reporter names where in the title's image it stopped, and its makers
    // documented what the common places mean: that advice is better than the switches'.
    let larp_crash = larp_crash_found(lines);
    let larp_crashed = larp_crash.is_some();
    found.extend(larp_crash);
    found.extend(water_target_found(lines));
    if !xmem && !larp_crashed && has(UNHANDLED_EXCEPTION_TOKENS) {
        // #364, #366: the code is the one the reporter printed (0xe06d7363 there), not an
        // example of another.
        let code = lines.iter().find_map(|line| exception_code(line.as_ref()));
        let what = exception_meaning(code.as_deref());
        // A D3D12 runtime the game could not use makes it throw (0xe06d7363) as it starts.
        let agility = found.iter().any(|(id, _)| *id == LOG_AGILITY_RUNTIME);
        let advice = if commit || refused || device_removed || agility {
            "It followed the problem named with it here (memory running out, the graphics driver stopping, or the D3D12 runtime), so the launch switches are not the cause: leave them as they are and follow the advice for that problem. If it still stops after that, send the report: it has the exception and the game's crash files."
        } else if context.script_switches {
            "Its switches are the ones the project's own play script sets, so leave them: send the report to the project's maker. It has the exception and the game's crash files."
        } else {
            "Open Launch options and clear the extra switches, then Play again. If it still stops, send the report: it has the exception and the game's crash files."
        };
        let detail = format!("{what} {advice}");
        found.push((
            LOG_UNHANDLED_EXCEPTION,
            Finding {
                title: "The game stopped with an unhandled exception.".to_string(),
                detail: detail.to_string(),
                fix: None,
                heavy: false,
                data: None,
                advice: None,
            },
        ));
    }
    // AMD's driver compiles the game's shaders with amdxc64.dll, which crashes on some of
    // them on RX 9060 XT and RX 9070 cards (larpcity/larp's troubleshooting, section 2B).
    if lines.iter().any(|line| amd_compiler_frame(line.as_ref())) {
        found.push((LOG_AMD_COMPILER, Finding {
            title: msg_str!("The AMD graphics driver's shader compiler (amdxc64.dll) crashed.").to_string(),
            detail: msg_str!("It crashed while compiling one of the game's shaders, which is known on Radeon RX 9060 XT and RX 9070 cards. Install the newest AMD driver, and play a build made for AMD cards (larp's AMD release, or larp-amd); then press Clear shader cache, so no shader compiled before is fed to the driver again. If one shader still crashes it, the build's LARP_LEAVE_OUT switch can skip it by its hash.").to_string(),
            fix: Some(FIX_DRIVER_PAGE),
            heavy: true,
            data: None,
            advice: None,
        }));
    }
    // Vesper names the title's own DLLs it found neither beside the program nor in itself
    // (#327): the game copy is partial. Only Vesper says so; VIctory runs without some of
    // them (XboxBvhBuilder.dll), so they are not required game files for every project.
    if let Some(names) = lines
        .iter()
        .find_map(|line| missing_title_dlls(line.as_ref()))
    {
        found.push((LOG_TITLE_DLLS, Finding {
            title: "The game copy is incomplete: some of its own files are missing.".to_string(),
            detail: format!(
                "The game's own files {} are not next to its program, so it stops at the start. Copy every file of your game package into the game folder, next to the game's program (not only the .rpf archives), then Play again. The launcher cannot download them.",
                names.join(", ")
            ),
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // NVIDIA's driver gives a D3D12 program a 512 MB shader heap, which larp fills right after
    // the loading screen; larp's own `nv-profile` raises it (larpcity/larp,
    // docs/troubleshooting-and-crashes.md, 2A).
    if device_removed && context.larp && context.nvidia {
        found.push((LOG_NVIDIA_SHADER_HEAP, Finding {
            title: msg_str!("NVIDIA's shader heap may be too small for larp.").to_string(),
            detail: msg_str!("NVIDIA's driver gives a D3D12 program 512 MB for shaders, and larp fills it right after the loading screen, which ends in a lost graphics device (0x887A0005). Open PowerShell as administrator in the build's folder and run .\\larp.exe nv-profile --mb 2048 (--mb 1024 on a card with 8 to 10 GB), then Play again. .\\larp.exe nv-profile alone shows the setting.").to_string(),
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    if device_removed {
        // What Fix and verify's device fix ([`FIX_GRAPHICS_DEVICE`]: Series S, a lower render
        // scale and the 8 GB card fix) reaches on the build that ran, so each is told only that
        // (#448: larp was told about the render scale and the memory fixes, which it never reads).
        let (detail, fix) = match context.commit_fix {
            CommitFix::Run => (
                msg_str!("Fix and verify turns on Series S and the 8 GB graphics card fix (smaller textures, grey in place of missing ones) and lowers the render scale a step. With Keep the game's own settings on, the render scale is left to the game."),
                Some(FIX_GRAPHICS_DEVICE),
            ),
            // `victory play` is given `--series-s` and the switches as `--set`, never the render
            // scale (native_nvidia_command).
            CommitFix::VictoryNvidia => (
                msg_str!("Fix and verify turns on Series S and the 8 GB graphics card fix (smaller textures, grey in place of missing ones). The launcher's render scale does not reach VIctory-NVIDIA started through its own play."),
                Some(FIX_GRAPHICS_DEVICE),
            ),
            // larp's guide for 0x887A0005: "AMD / Low VRAM: Use series-s.cmd, lower
            // stream_budget, delete Larp\cache" (larpcity/larp,
            // docs/troubleshooting-and-crashes.md, section 1). Its profile passes only `LARP_`
            // switches and the console, never the render scale or the texture switches.
            CommitFix::SeriesS if context.larp => (
                msg_str!("Fix and verify turns on Series S and, on a card with 10 GB of video memory or less, larp's Lower stream budget, as larp's troubleshooting guide gives for this error. The launcher's render scale and 8 GB graphics card fix do not reach larp."),
                Some(FIX_GRAPHICS_DEVICE),
            ),
            // ReVIctory's render scale is the Series X upscaler's (ReTerryDavis/ReVIctory,
            // crates/victory-loader/src/resolution.rs), and Vesper reads only `VESPER_` switches.
            CommitFix::SeriesS => (
                msg_str!("Fix and verify turns on Series S, which asks the card for less memory. This build reads neither the launcher's render scale nor the 8 GB graphics card fix."),
                Some(FIX_GRAPHICS_DEVICE),
            ),
            CommitFix::Nothing => (
                msg_str!("No launcher setting reaches this program, so Fix and verify has nothing to change here. Install the newest video driver, then Play again."),
                None,
            ),
        };
        found.push((
            LOG_DEVICE_REMOVED,
            Finding {
                title: msg_str!("The graphics driver stopped responding.").to_string(),
                detail: detail.to_string(),
                fix,
                heavy: false,
                data: None,
                advice: None,
            },
        ));
        // Heavy: left out of the quick fixes before Play, so only Fix and verify opens it.
        found.push((
            LOG_DEVICE_REMOVED,
            Finding {
                title: msg_str!("The video driver may be behind.").to_string(),
                detail: msg_str!("Fix and verify opens the maker's driver page; install what it offers, then Play again.").to_string(),
                fix: Some(FIX_DRIVER_PAGE),
                heavy: true,
                data: None,
                advice: None,
            },
        ));
    }
    if commit || refused {
        let (id, title, detail, fix) = if commit {
            (
                LOG_COMMIT_MEMORY,
                msg_str!("Windows ran short of memory for the game (RAM and page file)."),
                match context.commit_fix {
                    CommitFix::VictoryNvidia => msg_str!("The game asked Windows for more memory than RAM and the page file left, so shader pipelines were refused and their draws went missing. Close other programs, and let Windows manage the page file size (System, About, Advanced system settings, Performance, Virtual memory), then restart. Fix and verify turns on Series S and the memory saver, which on VIctory-NVIDIA started through its own play prepares two shaders at a time instead of up to eight. It leaves the render scale and output as they are: those are for the card's memory."),
                    CommitFix::SeriesS => msg_str!("The game asked Windows for more memory than RAM and the page file left, so shader pipelines were refused and their draws went missing. Close other programs, and let Windows manage the page file size (System, About, Advanced system settings, Performance, Virtual memory), then restart. Fix and verify turns on Series S, which asks Windows for less memory; the memory saver does not reach this build. It leaves the render scale and output as they are: those are for the card's memory."),
                    CommitFix::Nothing => msg_str!("The game asked Windows for more memory than RAM and the page file left, so shader pipelines were refused and their draws went missing. Close other programs, and let Windows manage the page file size (System, About, Advanced system settings, Performance, Virtual memory), then restart. No launcher setting changes how this build uses memory, so Fix and verify has nothing to repair here."),
                    CommitFix::Run => msg_str!("The game asked Windows for more memory than RAM and the page file left, so shader pipelines were refused and their draws went missing. Close other programs, and let Windows manage the page file size (System, About, Advanced system settings, Performance, Virtual memory), then restart. Fix and verify turns on Series S and the memory saver, which ask Windows for less memory. It leaves the render scale and output as they are: those are for the card's memory."),
                },
                // Nothing to repair: the advice is the page file and other programs, and the
                // log does not say "It is repaired automatically before the next Play".
                (context.commit_fix != CommitFix::Nothing).then_some(FIX_COMMIT_MEMORY),
            )
        } else {
            (
                LOG_OUT_OF_MEMORY,
                "The game ran out of memory.",
                "Fix and verify lowers the render scale, turns on the texture fix and the memory saver, and lowers an output above 1080p to 1080p.",
                Some(FIX_GRAPHICS_MEMORY),
            )
        };
        found.push((
            id,
            Finding {
                title: title.to_string(),
                detail: detail.to_string(),
                fix,
                heavy: false,
                data: None,
                advice: None,
            },
        ));
    }
    // #370: the loader could not map the game's program image it built into the cache folder
    // (Windows error 998, "image has no relocations; its preferred base may be taken"). The
    // file may be damaged, or another program holds that address in the game's process (an
    // overlay or a tool that hooks into games). Deleting the image makes the next Play write it
    // again; a restart frees the address when another program held it.
    if lines.iter().any(|line| cached_image_refused(line.as_ref())) {
        found.push((LOG_IMAGE_LOAD, Finding {
            title: msg_str!("The game could not load its program image from the cache.").to_string(),
            detail: msg_str!("Windows refused to load the game's program file that the build keeps in the project's cache folder. The file may be damaged, or another program may hold the memory it needs. Fix and verify deletes that file (the shader cache stays), and the next Play makes it again. If it happens again, close overlays and programs that hook into games, restart the PC, then Play again.").to_string(),
            fix: Some(FIX_IMAGE_CACHE),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // These must stay specific to real cache-read failures: the game logs a benign
    // "host pipeline library saved ..." line on every run, so a bare "pipeline library"
    // would delete the shader cache before every Play.
    if has(&[
        "pipelines.rejected",
        "host-pipelines.rejected",
        "pipeline library rejected",
        "pipeline cache rejected",
        "shader cache rejected",
        "corrupt",
        "failed to read the cache",
    ]) {
        found.push((LOG_CACHE_REJECTED, Finding {
            title: "The shader or pipeline cache could not be read.".to_string(),
            detail: "Fix and verify deletes the project's cache folder and checks that it is gone; the next Play fills it again.".to_string(),
            fix: Some(FIX_CACHE),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    if cfg!(target_os = "macos")
        && has(&[
            "cannot be opened because the developer cannot be verified",
            "is damaged and can't be opened",
            "Bad CPU type in executable",
        ])
    {
        found.push((LOG_MACOS_BLOCKED, Finding {
            title: "macOS refused to start the build.".to_string(),
            detail: "Gatekeeper blocked an unsigned program, or the build is for another processor. Fix and verify clears the quarantine flag; Bad CPU means a build made for Intel only (or Apple silicon only)."
                .to_string(),
            fix: Some(FIX_QUARANTINE),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    if has(&[
        "Access is denied",
        "permission denied",
        "os error 5",
        "os error 13",
        "Permission denied (os error 13)",
    ]) {
        found.push((LOG_PERMISSIONS, Finding {
            title: "A file or folder could not be written.".to_string(),
            detail: "Fix and verify clears read-only flags and proves the saves and cache folders writable.".to_string(),
            fix: Some(FIX_PERMISSIONS),
            heavy: false,
            data: None,
            advice: None,
        }));
    }
    // Nothing above says why the game ended: its exit code, and the last exception before it,
    // are what is left (exit_code.rs).
    if found.is_empty() {
        found.extend(exit_code_finding(lines));
    }
    found
}

/// larp stops on purpose (0xC0000409) when it cannot keep a host copy of the water's
/// render target: the wrong graphics chip, or a card whose memory is full.
fn water_target_found<S: AsRef<str>>(lines: &[S]) -> Option<(&'static str, Finding)> {
    lines
        .iter()
        .any(|line| line.as_ref().contains("WaterTarget: no host copy"))
        .then(|| (LOG_LARP_WATER_TARGET, Finding {
            title: msg_str!("The game could not keep its water picture in memory.").to_string(),
            detail: msg_str!("It stopped (WaterTarget: no host copy) because it ran on the wrong graphics chip or the card's memory was full. On a laptop or a PC with integrated graphics, set larp.exe to High performance in Windows Settings, System, Display, Graphics. With 6 to 8 GB of video memory, set Console profile to Series S and turn on Lower stream budget. Let Windows manage the page file size too (System, About, Advanced system settings, Performance, Virtual memory).").to_string(),
            fix: None,
            heavy: false,
            data: None,
            advice: None,
        }))
}

/// What larp's crash reporter's first known stop in `lines` means ([`larp_crash`]). A stall
/// sample's lines name frames, not where it stopped, so they are left out; a watchdog stop with
/// a stall sample before it says where the game stood instead (stall.rs).
fn larp_crash_found<S: AsRef<str>>(lines: &[S]) -> Option<(&'static str, Finding)> {
    let (offset, (title, detail)) = lines
        .iter()
        .filter(|line| !is_stall_line(line.as_ref()))
        .filter_map(|line| larp_crash_offset(line.as_ref()))
        .find_map(|offset| larp_crash(&offset).map(|said| (offset, said)))?;
    let stall = (offset == WATCHDOG_OFFSET)
        .then(|| stall_before_watchdog(lines))
        .flatten();
    Some(match stall {
        Some(stall) => (LOG_LARP_STALL, stall.finding()),
        None => (
            LOG_LARP_CRASH,
            Finding {
                title: title.to_string(),
                detail: detail.to_string(),
                fix: None,
                heavy: false,
                data: None,
                advice: None,
            },
        ),
    })
}

/// Applies the fix `id` to the game at `exe`, then checks it. Returns what was done.
#[cfg(test)]
pub(crate) fn fix(id: &str, exe: &Path, repo: &Path, cache: &Path) -> Result<String, String> {
    fix_logging(id, exe, repo, cache, &|_| {})
}

/// Applies the fix `id` and reports each check in `log`.
pub(crate) fn fix_logging(
    id: &str,
    exe: &Path,
    repo: &Path,
    cache: &Path,
    log: &dyn Fn(String),
) -> Result<String, String> {
    match id {
        FIX_AGILITY => fix_agility(exe, repo, cache, log),
        _ => Err(format!("There is no file fix called {id}.")),
    }
}
