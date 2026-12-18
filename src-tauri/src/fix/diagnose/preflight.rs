// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The checks before a game starts: what a project, its folders and this PC show, as findings
//! with their fixes.

use crate::fix::diagnose::agility_for_exe;
use crate::fix::diagnose::agility_ok;
use crate::fix::diagnose::agility_ready;
use crate::fix::diagnose::exe_names_agility;
use crate::fix::diagnose::from_log_in;
use crate::fix::diagnose::repo_switches;
use crate::fix::diagnose::Check;
use crate::fix::diagnose::Finding;
use crate::fix::diagnose::LogContext;
use crate::fix::diagnose::FIX_AGILITY;
use crate::fix::diagnose::FIX_BUILD;
use crate::fix::diagnose::FIX_DISK;
use crate::fix::diagnose::FIX_DRIVER_PAGE;
use crate::fix::diagnose::FIX_GAME_FILES;
use crate::fix::diagnose::FIX_PERMISSIONS;
use crate::fix::diagnose::FIX_QUARANTINE;
use crate::fix::diagnose::FIX_REPO_SWITCH;
use crate::fix::diagnose::FIX_TOOLS;
use std::path::Path;

/// Bytes the install drive needs free (6 GB); less is the "nearly full" finding.
pub(crate) const MIN_FREE_BYTES: u64 = 6 * 1024 * 1024 * 1024;
/// Characters of a project doc's line kept as a finding's title.
const DOC_TITLE_CHARS: usize = 120;

/// Whether a small file can be written, read back and removed in `dir`.
pub(crate) fn writable(dir: &Path) -> bool {
    if std::fs::create_dir_all(dir).is_err() {
        return false;
    }
    let probe = dir.join(format!(".romevi-write-{}", std::process::id()));
    let wrote = std::fs::write(&probe, b"probe").is_ok()
        && std::fs::read(&probe).is_ok_and(|bytes| bytes == b"probe");
    let _ = std::fs::remove_file(&probe);
    wrote
}

/// Problems to fix before the game starts.
pub(crate) fn preflight(check: &Check) -> Vec<Finding> {
    preflight_with_permissions(check, true)
}

pub(crate) fn preflight_with_permissions(check: &Check, probe_permissions: bool) -> Vec<Finding> {
    let mut found = Vec::new();
    let agility = agility_for_exe(check.exe, check.repo_dir);
    if !check.installed {
        found.push(Finding {
            title: "The build is missing or its program was deleted.".to_string(),
            detail:
                "Build downloads the newest version again and checks that its program is there."
                    .to_string(),
            fix: Some(FIX_BUILD),
            heavy: true,
            data: None,
            advice: None,
        });
    } else if cfg!(windows) && !agility_ok(check.exe.parent().unwrap_or(Path::new(".")), &agility) {
        found.push(Finding {
            title: "The D3D12 Agility SDK files are missing or not the expected version.".to_string(),
            detail: "The game needs them in D3D12\\ next to its exe, or device creation fails with 0x887E0003. Fix and verify finds the project's version, installs it and checks every hash.".to_string(),
            fix: Some(FIX_AGILITY),
            heavy: false,
            data: None,
            advice: None,
        });
    }
    // macOS: a program Gatekeeper or a lost permission bit refuses to start.
    if check.installed && check.exe.is_file() {
        #[cfg(unix)]
        {
            use crate::fix::diagnose::FIX_EXEC_BIT;
            use std::os::unix::fs::PermissionsExt;
            let executable = check
                .exe
                .metadata()
                .map(|meta| meta.permissions().mode() & 0o111 != 0)
                .unwrap_or(true);
            if !executable {
                found.push(Finding {
                    title: "The build's program is not marked executable.".to_string(),
                    detail: "macOS refuses to start it as it is. Fix and verify sets the execute bit and checks that the system sees it."
                        .to_string(),
                    fix: Some(FIX_EXEC_BIT),
                    heavy: false,
                    data: None,
                    advice: None,
                });
            }
        }
        if crate::platform::is_quarantined(check.exe) {
            found.push(Finding {
                title: "macOS holds the build in quarantine.".to_string(),
                detail: "Gatekeeper downloaded-build protection stops an unsigned program. Fix and verify clears the quarantine flag and checks it is gone."
                    .to_string(),
                fix: Some(FIX_QUARANTINE),
                heavy: false,
                data: None,
                advice: None,
            });
        }
    }
    if !check.game_ok {
        if check.game_dir.as_os_str().is_empty() {
            found.push(Finding {
                title: "No game folder is chosen.".to_string(),
                detail: "Choose your game folder with Browse, or let Fix and verify search the drives for every required file.".to_string(),
                fix: Some(FIX_GAME_FILES),
                heavy: false,
                data: None,
                advice: None,
            });
        } else {
            found.push(Finding {
                title: if check.unplugged {
                    "The drive holding your game files is not connected.".to_string()
                } else {
                    "Some required game files are missing from the chosen folder.".to_string()
                },
                detail: "Fix and verify looks in the chosen folder, under it, on the other drives and under the same path on a drive that changed letter, and asks for every required file before accepting a folder.".to_string(),
                fix: Some(FIX_GAME_FILES),
                heavy: false,
                data: None,
                advice: None,
            });
        }
    }
    if probe_permissions && (!writable(check.data) || !writable(check.cache)) {
        found.push(Finding {
            title: "The launcher cannot write its saves or cache folder.".to_string(),
            detail:
                "Fix and verify clears the read-only flags and writes a probe file in both folders."
                    .to_string(),
            fix: Some(FIX_PERMISSIONS),
            heavy: false,
            data: None,
            advice: None,
        });
    }
    if check.slow {
        if !crate::build::tools::detect().ready() {
            found.push(Finding {
                title: "Building is missing one or more tools.".to_string(),
                detail: format!(
                    "Fix and verify installs the missing Git, Rust or {} and looks again.",
                    crate::build::tools::BUILD_TOOLS.to_lowercase()
                ),
                fix: Some(FIX_TOOLS),
                heavy: true,
                data: None,
                advice: None,
            });
        }
        if check.free_bytes.is_some_and(|free| free < MIN_FREE_BYTES) {
            found.push(Finding {
                title: "The install drive is nearly full.".to_string(),
                detail: "Fix and verify removes the shader caches of other projects and checks the free space again.".to_string(),
                fix: Some(FIX_DISK),
                heavy: true,
                data: None,
                advice: None,
            });
        }
    }
    if check.installed {
        for (source, line, text, pairs, known) in repo_switches(check.repo_dir) {
            if !known && check.last_log.is_empty() && !check.slow {
                continue;
            }
            let pairs: Vec<(String, String)> = pairs
                .into_iter()
                .filter(|(name, _)| {
                    let prefix = format!("{name}=");
                    !check
                        .switches
                        .lines()
                        .any(|line| line.trim_start().starts_with(&prefix))
                })
                .collect();
            if pairs.is_empty() {
                continue;
            }
            let list = pairs
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect::<Vec<_>>()
                .join(" ");
            let title: String = text.chars().take(DOC_TITLE_CHARS).collect();
            found.push(Finding {
                title,
                detail: format!(
                    "{source}:{line} documents this problem and recommends {list}. Fix and verify adds it to this project's switches and reads it back."
                ),
                fix: Some(FIX_REPO_SWITCH),
                heavy: false,
                data: Some(
                    pairs
                        .iter()
                        .map(|(name, value)| format!("{name}={value}"))
                        .collect::<Vec<_>>()
                        .join("\n"),
                ),
                advice: None,
            });
        }
    }
    // The shipped known problems (known-problems/known-problems.json) that name this project.
    // They are suggestions only: no fix, and a switch the repo notes already named is skipped.
    if check.installed {
        if let (Some(slug), Ok(manifest)) = (
            check.repo_dir.file_name().and_then(|name| name.to_str()),
            crate::fix::known_problems::shipped(),
        ) {
            for entry in crate::fix::known_problems::matching(
                &manifest,
                slug,
                check.gpu,
                check.last_log,
                check.switches,
            ) {
                let name = entry.switch_name();
                let named = found.iter().any(|have| {
                    have.data.as_deref().is_some_and(|data| {
                        data.lines()
                            .any(|line| line.split('=').next() == Some(name))
                    })
                });
                if named {
                    continue;
                }
                found.push(Finding {
                    title: msg!(
                        "Known problem reported for this project: {summary}",
                        summary = entry.summary
                    ),
                    detail: msg!(
                        "Setting {switch} may help ({status}). Source: {source}. The launcher does not set it; add it to this project's switches yourself if it helps.",
                        switch = entry.switch,
                        status = entry.status_label(),
                        source = entry.source
                    ),
                    fix: None,
                    heavy: false,
                    data: None,
                    advice: None,
                });
            }
        }
    }
    // Advice for this PC (known_problems.rs): a switch that may suit its hardware. It is
    // offered with its evidence label and never applied by a fix; the player's Apply sets it.
    if check.installed {
        if let (Some(hardware), Some(slug), Ok(manifest)) = (
            check.hardware,
            check.repo_dir.file_name().and_then(|name| name.to_str()),
            crate::fix::known_problems::shipped(),
        ) {
            for entry in
                crate::fix::known_problems::advice_for(&manifest, slug, hardware, check.switches)
            {
                let Some(advice) = &entry.advice else {
                    continue;
                };
                let title = if crate::fix::known_problems::presentation(advice.evidence)
                    == crate::fix::known_problems::Presentation::Recommended
                {
                    msg!(
                        "Recommended setting for this PC: {summary}",
                        summary = entry.summary
                    )
                } else {
                    msg!(
                        "Possible setting for this PC: {summary}",
                        summary = entry.summary
                    )
                };
                found.push(Finding {
                    title,
                    detail: msg!(
                        "{switch}: {status}. Source: {source}. The launcher does not set it; Apply under Possible settings adds it to this project's switches.",
                        switch = advice.switch,
                        status = advice.evidence.label(),
                        source = advice.source
                    ),
                    fix: None,
                    heavy: false,
                    data: None,
                    advice: Some(entry.id.clone()),
                });
            }
        }
    }
    let log_findings = from_log_in(
        check.last_log,
        LogContext {
            agility_in_place: check.installed && agility_ready(check.exe, check.repo_dir),
            commit_fix: check.commit_fix,
            // Only the device advice reads it here: the shader heap one also needs `nvidia`.
            larp: crate::play::profile::for_program(check.exe)
                .is_some_and(|profile| profile.id == "larp"),
            ..LogContext::default()
        },
    );
    // The files can be in place and still unused: a program that does not export the
    // Agility symbols never looks in D3D12\. Say so rather than suggesting a file copy.
    if check.installed
        && log_findings.iter().any(|f| f.fix == Some(FIX_AGILITY))
        && !exe_names_agility(check.exe)
    {
        found.push(Finding {
            title: "The game's program does not load the D3D12 Agility SDK.".to_string(),
            detail: "The program does not export D3D12SDKVersion and D3D12SDKPath, so the D3D12\\ folder beside it is ignored. Build downloads the project's newest version and checks again; if it still does not export both, its maker has to add them.".to_string(),
            fix: Some(FIX_BUILD),
            heavy: true,
            data: None,
            advice: None,
        });
    }
    for finding in log_findings {
        if finding.fix == Some(FIX_DRIVER_PAGE) && check.gpu.is_none() {
            continue;
        }
        let duplicate = found.iter().any(|have| match (have.fix, finding.fix) {
            (Some(have_fix), Some(new_fix)) => have_fix == new_fix,
            _ => have.title == finding.title,
        });
        if !duplicate {
            found.push(finding);
        }
    }
    found
}
