// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The known problems' tests.

use super::pe_export::pe_export_u32;
use super::*;
use std::path::PathBuf;

#[test]
fn a_crash_in_amds_shader_compiler_is_named() {
    // #418: larp-amd on an RX 9060 XT.
    let log = ["  #21 amdxc64.dll+0x63114d", "  #28 D3D12Core.dll+0x10af92"];
    let found = from_log_ids(&log);
    assert!(found.iter().any(|(id, _)| *id == LOG_AMD_COMPILER));
    assert!(LOG_AMD_COMPILER.len() <= 64);
    assert!(from_log_ids(&["Loaded amdxc64.dll"])
        .iter()
        .all(|(id, _)| *id != LOG_AMD_COMPILER));
}

/// A game that lost its graphics device and said so only by its exit code (#400) still
/// gets the device-removed finding.
#[test]
fn a_device_removed_exit_code_alone_is_found() {
    let lines =
        [r#"ERROR: "<private>\target\x\release\victory.exe" ended with exit code: 0x887a0005"#];
    assert!(from_log_ids(&lines)
        .iter()
        .any(|(id, _)| *id == LOG_DEVICE_REMOVED));
}

fn temp(name: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("romevi-diagnose-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    root
}

/// A minimal 64-bit Windows program with one section that exports `name` as a u32 `value`.
fn program_exporting(name: &str, value: u32) -> Vec<u8> {
    let mut program = vec![0u8; 0x400];
    let put16 = |program: &mut Vec<u8>, at: usize, number: u16| {
        program[at..at + 2].copy_from_slice(&number.to_le_bytes())
    };
    let put32 = |program: &mut Vec<u8>, at: usize, number: u32| {
        program[at..at + 4].copy_from_slice(&number.to_le_bytes())
    };
    program[0..2].copy_from_slice(b"MZ");
    put32(&mut program, 0x3c, 0x40);
    program[0x40..0x44].copy_from_slice(b"PE\0\0");
    put16(&mut program, 0x44, 0x8664);
    put16(&mut program, 0x46, 1); // one section
    put16(&mut program, 0x44 + 16, 240); // optional header size
    put16(&mut program, 0x58, 0x20b); // PE32+
    put32(&mut program, 0x58 + 112, 0x1000); // export directory
    put32(&mut program, 0x58 + 116, 0x90);
    let section = 0x58 + 240;
    program[section..section + 5].copy_from_slice(b".data");
    put32(&mut program, section + 8, 0x200);
    put32(&mut program, section + 12, 0x1000);
    put32(&mut program, section + 16, 0x200);
    put32(&mut program, section + 20, 0x200);
    // Export directory at 0x1000 (file 0x200): one name.
    put32(&mut program, 0x200 + 24, 1);
    put32(&mut program, 0x200 + 28, 0x1040);
    put32(&mut program, 0x200 + 32, 0x1050);
    put32(&mut program, 0x200 + 36, 0x1060);
    put32(&mut program, 0x240, 0x1080); // function 0
    put32(&mut program, 0x250, 0x1070); // name 0
    put16(&mut program, 0x260, 0); // ordinal 0
    program[0x270..0x270 + name.len()].copy_from_slice(name.as_bytes());
    put32(&mut program, 0x280, value);
    program
}

#[test]
fn agility_follows_the_sdk_version_the_program_exports() {
    let program = program_exporting("D3D12SDKVersion", 614);
    assert_eq!(pe_export_u32(&program, "D3D12SDKVersion"), Some(614));
    assert_eq!(pe_export_u32(&program, "D3D12SDKPath"), None);
    assert_eq!(pe_export_u32(b"MZ not a program", "D3D12SDKVersion"), None);
    assert_eq!(
        pe_export_u32(
            &program_exporting("D3D12SDKVersionX", 614),
            "D3D12SDKVersion"
        ),
        None
    );

    let root = temp("sdk-version");
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let exe = root.join("vesper.exe");
    // #269: vesper exports 614; 1.620's files are not loaded for it.
    std::fs::write(&exe, &program).unwrap();
    let agility = agility_for_exe(&exe, &repo);
    assert_eq!(
        agility[0].1[0],
        AGILITY_BY_SDK.iter().find(|e| e.0 == 614).unwrap().2
    );
    assert_eq!(known_package(&agility), Some("1.614.1"));
    // An SDK version the launcher has no files for, and a program that exports none, keep
    // the pinned package.
    std::fs::write(&exe, program_exporting("D3D12SDKVersion", 9)).unwrap();
    assert_eq!(
        known_package(&agility_for_exe(&exe, &repo)),
        Some(PINNED_PACKAGE)
    );
    std::fs::write(&exe, b"MZ").unwrap();
    assert_eq!(agility_for_exe(&exe, &repo), agility_for(&repo));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_pinned_package_is_the_table_entry_of_its_sdk_version() {
    let (_, package, core, layers) = AGILITY_BY_SDK.iter().find(|e| e.0 == 620).unwrap();
    assert_eq!(*package, PINNED_PACKAGE);
    assert_eq!(*core, AGILITY_PINNED[0].1);
    assert_eq!(*layers, AGILITY_PINNED[1].1);
    for (sdk, package, ..) in AGILITY_BY_SDK {
        assert!(package.starts_with(&format!("1.{sdk}.")), "{package}");
    }
}

#[test]
fn agility_files_left_under_build_are_fixed_and_checked() {
    let root = temp("build");
    let exe = root.join("diag").join("victory.exe");
    std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
    std::fs::write(&exe, b"exe").unwrap();
    // Not the real Microsoft files, so the build's copy must not be used as-is.
    let source = root
        .join("diag")
        .join("build")
        .join("victory-1")
        .join("out")
        .join("D3D12");
    std::fs::create_dir_all(&source).unwrap();
    std::fs::write(source.join("D3D12Core.dll"), b"core").unwrap();
    std::fs::write(source.join("d3d12SDKLayers.dll"), b"layers").unwrap();

    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    let check = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &repo,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &[],
        switches: "",
        installed: true,
        game_ok: true,
        unplugged: false,
        slow: false,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    let findings = preflight(&check);
    assert_eq!(findings.len(), 1);
    // On macOS the same build first trips the missing execute bit; the
    // Agility check is a Windows one.
    assert_eq!(
        findings[0].fix,
        Some(if cfg!(windows) {
            FIX_AGILITY
        } else {
            FIX_EXEC_BIT
        })
    );
    // The build's files are not the real Microsoft ones, so the fix falls back
    // to Microsoft's package (this needs the network).
    if cfg!(windows) {
        if let Err(error) = fix(FIX_AGILITY, &exe, &repo, &root.join("cache")) {
            eprintln!("network fix skipped: {error}");
        }
        assert!(agility_ok(exe.parent().unwrap(), &agility_for(&repo)));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_project_naming_its_package_is_read() {
    let root = temp("project");
    std::fs::write(
        root.join("build.rs"),
        r#"
        ("D3D12Core.dll", "70a6d47d335b4a15180544c01a35b84474522a369dc582d85fe057313a3aeaa0"),
        ("d3d12SDKLayers.dll", "3140822f550003d322b0a0681e0c40af7364c561296a1d7eeb96b3258c9cd32d"),
        "#,
    )
    .unwrap();
    let agility = agility_for(&root);
    assert_eq!(agility.len(), 2);
    assert_eq!(agility[0].1, vec![AGILITY_PINNED[0].1.to_string()]);
    assert_eq!(agility[1].1, vec![AGILITY_PINNED[1].1.to_string()]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_package_hash_beside_the_file_hash_does_not_hide_it() {
    // A project's fetch script often names both its package's SHA-256 and the
    // DLL's, with a comment that mentions the DLL on the line above. The package
    // hash must not be mistaken for the file's: every hash near the name is a
    // candidate, so the real one is still found.
    let root = temp("two-hashes");
    let package = "9880aa91602dd51dd6cf7911a2bca7a2323513b15338573cde014b3356eeaff2";
    let core = "8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d";
    std::fs::write(
        root.join("get-d3d12.ps1"),
        format!(
            "# The SHA-256 of the copies tested (D3D12Core.dll 1.614.1.0).\n\
             $package = '{package}'\n\
             $core = '{core}'\n"
        ),
    )
    .unwrap();
    let agility = agility_for(&root);
    // Only the file the project named, with both hashes kept as candidates.
    assert_eq!(agility.len(), 1);
    assert_eq!(agility[0].0, "D3D12Core.dll");
    assert!(agility[0].1.contains(&core.to_string()));
    assert!(agility[0].1.contains(&package.to_string()));
    // A file whose hash is the second candidate (the file hash) passes the check,
    // though the package hash is listed first; a file matching neither fails.
    let dir = root.join("game");
    std::fs::create_dir_all(dir.join("D3D12")).unwrap();
    let bytes = b"pretend-d3d12core";
    let set = vec![(
        "D3D12Core.dll".to_string(),
        vec![package.to_string(), sha256(bytes)],
    )];
    std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), bytes).unwrap();
    assert!(agility_ok(&dir, &set));
    std::fs::write(dir.join("D3D12").join("D3D12Core.dll"), b"something else").unwrap();
    assert!(!agility_ok(&dir, &set));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_agility_versions_near_the_package_are_read() {
    // A package version on a line that names the package or a DLL is a candidate; a
    // file version's fourth part is dropped, and unrelated numbers are ignored.
    assert_eq!(
        versions_in("Microsoft.Direct3D.D3D12 1.614.1, D3D12Core.dll 1.614.1.0"),
        vec!["1.614.1"]
    );
    assert_eq!(
        versions_in("param([string]$Version = '1.620.2')"),
        vec!["1.620.2"]
    );
    assert!(versions_in("Windows 11 22H2 build 22623, D3D12 1.0.0").is_empty());

    let root = temp("versions");
    std::fs::write(
        root.join("get-d3d12.ps1"),
        "param([string]$Version = '1.614.1')\n\
         # Microsoft.Direct3D.D3D12 1.614.1, D3D12Core.dll 1.614.1.0.\n\
         $core = '8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d'\n",
    )
    .unwrap();
    // A stray version that names neither the package nor a DLL is not picked up.
    std::fs::write(root.join("notes.txt"), "built against runtime 1.700.0\n").unwrap();
    assert_eq!(pinned_versions(&root), vec!["1.614.1"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn victory_nvidia_fetch_script_is_read_with_its_version_and_dll_hash_first() {
    // scripts/get-d3d12.ps1 of trustno1-coder/VIctory-NVIDIA (df2daaf and later): the
    // DLL's hash must come first after its name, and the package's version must be
    // read so the launcher tries Microsoft's 1.614.1 package before the newest list.
    let root = temp("victory-nvidia");
    std::fs::write(
        root.join("get-d3d12.ps1"),
        "param(\n\
         \x20   [string]$Version = '1.614.1',\n\
         \x20   [string]$To = ''\n\
         )\n\
         # The SHA-256 of the copies tested: D3D12Core.dll 1.614.1.0 first, since launchers take the first hash after\n\
         # that name as the DLL's (ROME VI's \"Fix and verify\" took the package's and then refused every package).\n\
         $core = '8A23D826B25B4329522FF451CB52B7F2B34D7F2913CFEB878371CE8BD765FE2D'\n\
         # The package it comes in, Microsoft.Direct3D.D3D12 1.614.1.\n\
         $package = '9880AA91602DD51DD6CF7911A2BCA7A2323513B15338573CDE014B3356EEAFF2'\n\
         $url = \"https://api.nuget.org/v3-flatcontainer/microsoft.direct3d.d3d12/$Version/microsoft.direct3d.d3d12.$Version.nupkg\"\n",
    )
    .unwrap();
    assert_eq!(pinned_versions(&root), vec!["1.614.1"]);
    let agility = agility_from_project(&root);
    assert_eq!(agility.len(), 1);
    assert_eq!(agility[0].0, "D3D12Core.dll");
    let core = "8a23d826b25b4329522ff451cb52b7f2b34d7f2913cfeb878371ce8bd765fe2d";
    let package = "9880aa91602dd51dd6cf7911a2bca7a2323513b15338573cde014b3356eeaff2";
    assert_eq!(agility[0].1[0], core);
    assert!(agility[0].1.iter().any(|sha| sha == package));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_version_in_an_msbuild_or_source_file_is_read() {
    // A Visual Studio project names its package in a .csproj or .props file, and a
    // C++ build may name it in a header; neither extension was scanned before.
    let root = temp("msbuild");
    std::fs::write(
        root.join("Game.vcxproj"),
        "<PackageReference Include=\"Microsoft.Direct3D.D3D12\" Version=\"1.616.0\" />\n",
    )
    .unwrap();
    std::fs::write(
        root.join("d3d12.h"),
        "// Microsoft.Direct3D.D3D12 1.617.2 is the one built against.\n",
    )
    .unwrap();
    // A binary-looking file type is still ignored.
    std::fs::write(root.join("art.png"), "Microsoft.Direct3D.D3D12 1.999.0\n").unwrap();
    // The order of the files is not fixed, so compare the set.
    let mut found = pinned_versions(&root);
    found.sort();
    assert_eq!(found, vec!["1.616.0", "1.617.2"]);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn every_problem_has_its_own_fix() {
    let root = temp("kinds");
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"exe").unwrap();
    let log = vec![
        "Agility SDK runtime missing".to_string(),
        "DXGI_ERROR_DEVICE_REMOVED 0x887A0005".to_string(),
        "out of memory 0x8007000E".to_string(),
        "host-pipelines.rejected".to_string(),
        "Access is denied (os error 5)".to_string(),
    ];
    let found = from_log(&log);
    for fix_id in [
        FIX_GRAPHICS_DEVICE,
        FIX_DRIVER_PAGE,
        FIX_GRAPHICS_MEMORY,
        FIX_CACHE,
        FIX_PERMISSIONS,
    ] {
        assert!(
            found.iter().any(|finding| finding.fix == Some(fix_id)),
            "missing {fix_id}"
        );
    }
    // The log is a Windows one; the Agility check stays Windows-only.
    assert_eq!(
        found.iter().any(|f| f.fix == Some(FIX_AGILITY)),
        cfg!(windows)
    );
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_benign_pipeline_library_save_does_not_wipe_the_cache() {
    // Logged on every normal run; must not be read as a cache failure.
    let good = vec![
        "INFO victory_gpu::pipeline::library: host pipeline library saved bytes=8076908 made=413 loaded=407".to_string(),
    ];
    assert!(from_log(&good).iter().all(|f| f.fix != Some(FIX_CACHE)));
    // A real rejection still is.
    let bad = vec!["victory_gpu::pipeline::library: pipeline library rejected".to_string()];
    assert!(from_log(&bad).iter().any(|f| f.fix == Some(FIX_CACHE)));
}

#[test]
fn short_commit_is_told_from_a_full_card() {
    // VIctory-NVIDIA v2026.11.29.01 on an RTX 4060 with 16 GB of RAM: the memory guard and
    // the driver's refusals, 1137 pipelines never made.
    let commit = vec![
        r#"WARN victory_gpu::memguard: memory guard: a compile is put off (it is made again later; the process goes on) what="c0ffd16bf5bacb43" so_far=1024 free_physical_mb=1664 free_commit_mb=1765 reason="the commit left would fall under its floor""#.to_string(),
        r#"WARN victory_gpu::pipeline::refused: host pipeline failed (logged once per key) key="37e19ccb4f889f63" stage="compute" hr=0x8007000e lacks="" reason="compute 0x8007000e""#.to_string(),
    ];
    let found = from_log(&commit);
    let memory: Vec<_> = found
        .iter()
        .filter(|f| matches!(f.fix, Some(FIX_GRAPHICS_MEMORY | FIX_COMMIT_MEMORY)))
        .collect();
    assert_eq!(memory.len(), 1, "one finding, so the fix runs once");
    // Windows' commit, not the card: the lighter fix.
    assert_eq!(memory[0].fix, Some(FIX_COMMIT_MEMORY));
    assert!(memory[0].title.contains("page file"));
    // The guard's line alone is a compile made later: no finding.
    assert!(from_log(&commit[..1]).is_empty());
    // A refusal alone (the card's own memory) keeps the plain finding.
    let card = vec![commit[1].clone()];
    let found = from_log(&card);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].title, "The game ran out of memory.");
}

#[test]
fn a_missing_build_is_a_heavy_finding() {
    let root = temp("missing-build");
    let exe = root.join("diag").join("victory.exe");
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let check = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &root,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &[],
        switches: "",
        installed: false,
        game_ok: true,
        unplugged: false,
        slow: false,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    let found = preflight(&check);
    let build = found
        .iter()
        .find(|f| f.fix == Some(FIX_BUILD))
        .expect("the missing build is reported");
    assert!(build.heavy);
    assert!(found.iter().all(|f| f.fix != Some(FIX_AGILITY)));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_repo_known_problem_switch_becomes_a_finding() {
    let root = temp("repo-switch");
    std::fs::write(
        root.join("README.md"),
        "# Fork\n\n## Latest\n\n- No switches here.\n\n### Known problems\n\n- **Crash after 30 s:** set `VICTORY_BVH_BUILDER=0` to play until it is fixed.\n\n## Older\n\n- set `VICTORY_OLD=1` to play.\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"exe").unwrap();
    let check = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &root,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &[],
        switches: "",
        installed: true,
        game_ok: true,
        unplugged: false,
        slow: true,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    let found = preflight(&check);
    let guide = found
        .iter()
        .find(|f| f.fix == Some(FIX_REPO_SWITCH))
        .expect("the repo's switch is a finding");
    assert_eq!(guide.data.as_deref(), Some("VICTORY_BVH_BUILDER=0"));
    assert!(guide.detail.contains("README.md:"));
    assert!(found
        .iter()
        .all(|f| f.data.as_deref() != Some("VICTORY_OLD=1")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn only_a_stated_known_problem_is_used_before_a_crash() {
    let root = temp("repo-known");
    std::fs::write(
        root.join("README.md"),
        "# Fork\n\n### Newest\n\n- **Known problem: a crash.** Until traced, set `VICTORY_A=0` to play.\n- **Water:** set `VICTORY_B=1` for its colour.\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"exe").unwrap();
    let base = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &root,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &[],
        switches: "",
        installed: true,
        game_ok: true,
        unplugged: false,
        slow: false,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    let quiet = preflight(&base);
    assert_eq!(
        quiet
            .iter()
            .find(|f| f.fix == Some(FIX_REPO_SWITCH))
            .and_then(|f| f.data.clone()),
        Some("VICTORY_A=0".to_string())
    );
    assert!(quiet
        .iter()
        .all(|f| f.data.as_deref() != Some("VICTORY_B=1")));
    // After a crash the newest section's other suggestions are used too.
    let crash = vec!["ERROR: crash".to_string()];
    let loud = Check {
        last_log: &crash,
        ..base
    };
    let found = preflight(&loud);
    assert!(found
        .iter()
        .any(|f| f.data.as_deref() == Some("VICTORY_B=1")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_repo_switch_already_set_is_not_a_finding() {
    let root = temp("repo-set");
    std::fs::write(
        root.join("README.md"),
        "### Known problems\n\n- Crash: set `VICTORY_A=0` to play.\n",
    )
    .unwrap();
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(root.join("cache")).unwrap();
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"exe").unwrap();
    let check = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &root,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &[],
        switches: "VICTORY_A=1",
        installed: true,
        game_ok: true,
        unplugged: false,
        slow: false,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    assert!(preflight(&check)
        .iter()
        .all(|f| f.fix != Some(FIX_REPO_SWITCH)));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_wrong_source_file_is_not_copied() {
    let root = temp("source");
    let dest = root.join("D3D12");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("D3D12Core.dll"), b"wrong core").unwrap();
    let log = |_| {};
    assert!(write_verified(
        &dest.join("D3D12Core.dll"),
        b"wrong core",
        AGILITY_PINNED[0].1,
        &log
    )
    .is_err());
    assert_eq!(
        std::fs::read(dest.join("D3D12Core.dll")).unwrap(),
        b"wrong core"
    );
    assert!(!dest.join("D3D12Core.part").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_checked_file_replaces_an_old_copy() {
    let root = temp("write");
    let dest = root.join("D3D12Core.dll");
    std::fs::write(&dest, b"old").unwrap();
    let good = b"good";
    write_verified(&dest, good, &sha256(good), &|_| {}).unwrap();
    assert_eq!(std::fs::read(&dest).unwrap(), good);
    assert!(!root.join("D3D12Core.part").exists());
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn writable_folders_are_probed_and_read_back() {
    let root = temp("writable");
    assert!(writable(&root.join("data")));
    let file = root.join("a-file");
    std::fs::write(&file, b"x").unwrap();
    assert!(!writable(&file));
    // The probe does not stay behind.
    assert!(!std::fs::read_dir(root.join("data"))
        .unwrap()
        .flatten()
        .any(|e| e.file_name().to_string_lossy().starts_with(".romevi-write")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_crash_log_names_the_known_problem() {
    let lines = vec!["Error: Agility SDK runtime missing: D3D12Core.dll not found".to_string()];
    let found = from_log(&lines);
    // A Windows-only problem: it is not raised on macOS.
    assert_eq!(found.len(), usize::from(cfg!(windows)));
    if cfg!(windows) {
        assert_eq!(found[0].fix, Some(FIX_AGILITY));
    }
    assert!(from_log(&["ok".to_string()]).is_empty());
}

#[test]
fn a_root_signature_refusal_points_at_the_agility_sdk() {
    // The log from issue #3: the inbox runtime refuses flags only Agility knows.
    let lines = vec![
        "host root signature refused error=The parameter is incorrect. (0x80070057)".to_string(),
        "root signature: Unsupported bit-flag set (root signature flags c00).".to_string(),
    ];
    let found = from_log(&lines);
    // A Windows-only problem: it is not raised on macOS or Linux.
    assert_eq!(found.len(), usize::from(cfg!(windows)));
    if cfg!(windows) {
        assert_eq!(found[0].fix, Some(FIX_AGILITY));
    }
}

#[test]
fn a_refusal_with_the_agility_files_in_place_points_at_the_driver() {
    // #344 (deVIant, GTX 1080 Ti): the files were copied and checked before the start
    // (telemetry "fixes agility-dlls; Agility 1.620.2") and the refusal came again.
    let lines = vec![
        "host root signature refused error=The parameter is incorrect. (0x80070057)".to_string(),
        "root signature: Unsupported bit-flag set (root signature flags c00).".to_string(),
    ];
    let found = from_log_ids_in(
        &lines,
        LogContext {
            agility_in_place: true,
            ..LogContext::default()
        },
    );
    assert_eq!(found.len(), usize::from(cfg!(windows)));
    if cfg!(windows) {
        let (id, finding) = &found[0];
        assert_eq!(*id, LOG_AGILITY_RUNTIME);
        assert_eq!(finding.fix, Some(FIX_DRIVER_PAGE));
        assert!(finding.detail.contains("in place and checked"));
        assert!(!found.iter().any(|(_, f)| f.fix == Some(FIX_AGILITY)));
    }
}

#[test]
fn agility_is_not_ready_without_its_files_or_exports() {
    let root = temp("agility-ready");
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"no exports").unwrap();
    assert!(!agility_ready(&exe, &root));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_shader_model_6_6_refusal_points_at_the_agility_sdk() {
    let lines = vec!["error: shader model 6.6 is not supported by this device".to_string()];
    let found = from_log(&lines);
    let hint = found
        .iter()
        .find(|f| f.title.contains("shader model 6.6"))
        .expect("a shader model 6.6 finding");
    assert_eq!(hint.fix, Some(FIX_AGILITY));
    // Unrelated log lines do not raise it.
    let other = vec!["shader model 6.5 compiled".to_string()];
    assert!(!from_log(&other)
        .iter()
        .any(|f| f.title.contains("shader model 6.6")));
}

#[test]
fn a_build_that_refuses_other_launchers_is_named_without_a_fix() {
    // KLBF Lab v26.11.9's text on stderr when `run` has no KLBF_LAUNCHER.
    let lines = vec![
        "KLBF Lab starts only from its own launcher: it prepares the shaders and settings the game needs.".to_string(),
    ];
    let found = from_log(&lines);
    let hint = found
        .iter()
        .find(|f| f.title.contains("its own launcher"))
        .expect("an own-launcher finding");
    assert_eq!(hint.fix, None);
}

#[test]
fn a_refused_title_reservation_is_named_and_not_blamed_on_switches_or_memory() {
    // From upstream issue #2081 (v2026.11.29.01), the reservation then the stop.
    let lines = vec![
        "WARN victory_hle::modules::xmem: XMemVirtualAlloc refused size=6538919936 kind=0x42000 flags=0x23 error=Not enough memory resources are available to process this command. (os error 8)".to_string(),
        "VIctory: unhandled exception 0x80000003 at victory-image-0000+0x1e6c284 on thread 1234".to_string(),
    ];
    let found = from_log(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert!(found[0].title.contains("reserve the game's memory"));
    assert!(found[0].detail.contains("Restore previous build"));
}

#[test]
fn the_commit_memory_finding_names_victory_nvidia_only_on_its_own_play() {
    // #378: another build was told what the memory saver does on VIctory-NVIDIA; #387 is
    // that build started through `victory play`, where the sentence holds.
    let lines = vec![
        r#"WARN victory_gpu::memguard: memory guard: a compile is put off (it is made again later; the process goes on) what="c0ffd16bf5bacb43" so_far=1024 free_physical_mb=1664 free_commit_mb=1765 reason="the commit left would fall under its floor""#.to_string(),
        r#"WARN victory_gpu::pipeline::refused: host pipeline failed (logged once per key) key="37e19ccb4f889f63" stage="compute" hr=0x8007000e lacks="" reason="compute 0x8007000e""#.to_string(),
    ];
    let commit = |context| {
        from_log_ids_in(&lines, context)
            .into_iter()
            .find(|(id, _)| *id == LOG_COMMIT_MEMORY)
            .expect("the commit finding")
            .1
    };
    let other = commit(LogContext::default());
    assert!(!other.detail.contains("VIctory"), "{}", other.detail);
    assert!(other.detail.contains("ask Windows for less memory"));
    let native = commit(LogContext {
        commit_fix: CommitFix::VictoryNvidia,
        ..LogContext::default()
    });
    assert!(
        native
            .detail
            .contains("on VIctory-NVIDIA started through its own play"),
        "{}",
        native.detail
    );
    assert_eq!(native.fix, Some(FIX_COMMIT_MEMORY));
}

#[test]
fn the_commit_memory_finding_says_what_each_runtime_gets() {
    // #444: another build was told about VIctory-NVIDIA's "up to eight" workers.
    let lines = vec![
        r#"WARN victory_gpu::memguard: memory guard: a compile is put off (it is made again later; the process goes on) what="c0ffd16bf5bacb43" so_far=1024 free_physical_mb=1664 free_commit_mb=1765 reason="the commit left would fall under its floor""#.to_string(),
        r#"WARN victory_gpu::pipeline::refused: host pipeline failed (logged once per key) key="37e19ccb4f889f63" stage="compute" hr=0x8007000e lacks="" reason="compute 0x8007000e""#.to_string(),
    ];
    let commit = |commit_fix| {
        from_log_ids_in(
            &lines,
            LogContext {
                commit_fix,
                ..LogContext::default()
            },
        )
        .into_iter()
        .find(|(id, _)| *id == LOG_COMMIT_MEMORY)
        .expect("the commit finding")
        .1
    };
    let page_file = "let Windows manage the page file size";
    for reach in [
        CommitFix::Run,
        CommitFix::VictoryNvidia,
        CommitFix::SeriesS,
        CommitFix::Nothing,
    ] {
        let found = commit(reach);
        assert!(
            found.detail.contains(page_file),
            "{reach:?}: {}",
            found.detail
        );
        assert!(found.detail.contains("Close other programs"), "{reach:?}");
        assert_eq!(
            found.detail.contains("VIctory-NVIDIA"),
            reach == CommitFix::VictoryNvidia,
            "{reach:?}: {}",
            found.detail
        );
    }
    // larp, ReVIctory: Series S only, never the memory saver's effect.
    let series_s = commit(CommitFix::SeriesS);
    assert!(series_s
        .detail
        .contains("the memory saver does not reach this build"));
    assert!(!series_s.detail.contains("two shaders"));
    assert_eq!(series_s.fix, Some(FIX_COMMIT_MEMORY));
    // Nothing reaches the build: no fix, so nothing is "repaired automatically".
    let nothing = commit(CommitFix::Nothing);
    assert_eq!(nothing.fix, None);
    assert!(!nothing.detail.contains("turns on"), "{}", nothing.detail);
    assert!(nothing.title.contains("page file"));
}

#[test]
fn the_title_memory_finding_names_no_project() {
    // Other forks log the same refusal; one was told about "this release of VIctory-NVIDIA".
    let refused = "WARN victory_hle::modules::xmem: XMemVirtualAlloc refused size=6538919936 kind=0x42000 flags=0x23 error=Not enough memory resources are available to process this command. (os error 8)";
    let start = vec![refused.to_string()];
    let playing = vec![
        "INFO victory_gpu::queue: frame presented frame=2048".to_string(),
        refused.to_string(),
    ];
    for lines in [&start, &playing] {
        for (id, finding) in from_log_ids(lines) {
            assert!(
                !finding.title.contains("VIctory") && !finding.detail.contains("VIctory"),
                "{id}: {}",
                finding.detail
            );
            assert!(
                !finding.detail.contains("next release fixes"),
                "{}",
                finding.detail
            );
        }
    }
}

#[test]
fn a_title_window_filled_while_playing_points_at_series_s_and_dlss() {
    // Series X with DLSS on, some seconds in: a later reservation is refused.
    let lines = vec![
        "INFO victory_gpu::queue: frame presented (since the last line: draws and dispatches, and those run on the host) frame=2048 draws=1022 drawn=1022 dispatches=362 dispatched=362".to_string(),
        "WARN victory_hle::modules::xmem: XMemVirtualAlloc: no room at first in the title's window size=2171535360 kind=0x42000 flags=0x23 error=Not enough memory resources are available to process this command. (os error 8) largest_free_mb=1577 free_runs=19 spare_given_back=false at=0x0".to_string(),
        "WARN victory_hle::modules::xmem: XMemVirtualAlloc refused size=2171535360 kind=0x42000 flags=0x23 error=Not enough memory resources are available to process this command. (os error 8)".to_string(),
        "VIctory: unhandled exception 0x80000003 at victory-image-0000.dll+0x5eb1fcc (breakpoint cc eb f8 cc)".to_string(),
    ];
    let found = from_log_ids(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, LOG_XMEM_RESERVE);
    assert!(found[0].1.title.contains("ran out of the memory range"));
    assert!(found[0].1.detail.contains("Series S"));
    assert!(found[0].1.detail.contains("DLSS"));
}

#[test]
fn a_failed_commit_in_the_title_window_is_the_same_problem_not_the_switches() {
    // The commit fails instead, and the game stops on a C++ exception (0xe06d7363);
    // the frame-time summary comes after the stop.
    let lines = vec![
        "WARN victory_hle::modules::xmem: XMemVirtualAlloc: no room at first in the title's window size=8294400 kind=0x203000 flags=0x3 error=Not enough memory resources are available to process this command. (os error 8) largest_free_mb=1 free_runs=3 spare_given_back=false at=0x0".to_string(),
        "WARN victory_hle::modules::xmem: committing virtual memory failed len=8294400 error=Not enough memory resources are available to process this command. (os error 8)".to_string(),
        "VIctory: unhandled exception 0xe06d7363 at KERNELBASE.dll+0xc73fa (C++ .H = 0x00000001 thrown)".to_string(),
        "INFO victory_gpu::frame_times: frame times: 446 frames, median 1.4 ms, p95 2.1, p99 25.3, longest 219.3; 1 over 50 ms, 1 over 100 ms".to_string(),
    ];
    let found = from_log_ids(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, LOG_XMEM_RESERVE);
    assert!(found[0].1.detail.contains("Console profile"));
}

#[test]
fn room_found_after_a_first_miss_is_not_a_refusal() {
    let lines = vec![
        "WARN victory_hle::modules::xmem: XMemVirtualAlloc: no room at first in the title's window size=8294400 kind=0x203000 flags=0x3 error=Not enough memory resources are available to process this command. (os error 8) largest_free_mb=1 free_runs=3 spare_given_back=true at=0x0".to_string(),
    ];
    assert!(!from_log_ids(&lines)
        .iter()
        .any(|(id, _)| *id == LOG_XMEM_RESERVE));
    assert!(!title_window_refused(
        "committing virtual memory failed len=4096 (os error 1455)"
    ));
}

#[test]
fn an_unhandled_exception_is_named_with_the_switches_as_the_likely_cause() {
    let lines = vec!["VIctory: unhandled exception 0x80000003 at game_scarlett_master.exe+0x1ce6e13 on thread 3848".to_string()];
    let found = from_log(&lines);
    let hint = found
        .iter()
        .find(|f| f.title.contains("unhandled exception"))
        .expect("an unhandled exception finding");
    assert_eq!(hint.fix, None);
    assert!(hint.detail.contains("Launch options"));
    assert!(!from_log(&["all good".to_string()])
        .iter()
        .any(|f| f.title.contains("unhandled exception")));
}

#[test]
fn an_unhandled_exception_names_its_own_code() {
    // #364, #366: ReVIctory stopped on 0xe06d7363 and the advice named 0x80000003.
    let cpp = "VIctory: unhandled exception 0xE06D7363 at KERNELBASE.dll+0xc73fa (C++ .H = 0x00000001 thrown)";
    assert_eq!(exception_code(cpp).as_deref(), Some("0xe06d7363"));
    assert_eq!(exception_code("VIctory: unhandled exception at x"), None);
    let found = from_log_ids(&[cpp.to_string()]);
    let (_, hint) = found
        .iter()
        .find(|(id, _)| *id == LOG_UNHANDLED_EXCEPTION)
        .expect("an unhandled exception finding");
    assert!(hint.detail.contains("0xe06d7363"), "{}", hint.detail);
    assert!(hint.detail.contains("C++ exception"), "{}", hint.detail);
    assert!(!hint.detail.contains("0x80000003"), "{}", hint.detail);
    let breakpoint = from_log(&["Leonida: unhandled exception 0x80000003 at x".to_string()]);
    assert!(breakpoint[0]
        .detail
        .contains("0x80000003, a breakpoint trap"));
    let other = from_log(&["VIctory: unhandled exception 0xc000001d at x".to_string()]);
    assert!(other[0].detail.contains("exception 0xc000001d"));
}

#[test]
fn a_cached_program_image_the_loader_refused_is_cleared() {
    // #370: VIctory-NVIDIA's loader could not map its cached image (os error 998).
    let lines = vec![
        r"Error: LoadLibraryExW(<private>\cache\trustno1-coder_VIctory-NVIDIA\images\victory-image-77012e117492312b.dll) failed: Invalid access to memory location. (os error 998) (image has no relocations; its preferred base may be taken)".to_string(),
    ];
    let found = from_log_ids(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, LOG_IMAGE_LOAD);
    assert_eq!(found[0].1.fix, Some(FIX_IMAGE_CACHE));
    assert!(found[0].1.detail.contains("restart the PC"));
    // Another library that failed to load is not this.
    assert!(
        from_log_ids(&[r"LoadLibraryExW(C:\x\nvngx_dlss.dll) failed".to_string()])
            .iter()
            .all(|(id, _)| *id != LOG_IMAGE_LOAD)
    );
    assert!(LOG_IMAGE_LOAD.len() <= 64);
}

#[test]
fn a_cpp_exception_after_a_refused_d3d12_runtime_does_not_blame_the_switches() {
    let lines = vec![
        "ERROR victory_gpu::device: root signature refused: Unsupported bit-flag set".to_string(),
        "VIctory: unhandled exception 0xe06d7363 at KERNELBASE.dll+0xc73fa".to_string(),
    ];
    let found = from_log_ids(&lines);
    let (_, hint) = found
        .iter()
        .find(|(id, _)| *id == LOG_UNHANDLED_EXCEPTION)
        .expect("the exception is still named");
    if cfg!(windows) {
        assert!(found.iter().any(|(id, _)| *id == LOG_AGILITY_RUNTIME));
        assert!(hint.detail.contains("not the cause"), "{}", hint.detail);
        assert!(!hint.detail.contains("clear the extra switches"));
    }
}

#[test]
fn a_game_program_the_build_cannot_find_is_named() {
    // #320: vesper was given the game's program and Windows did not find it.
    let lines: Vec<String> = [
        r"Error: reading D:\Games\GTA\game_scarlett_master.exe",
        "",
        "Caused by:",
        "    The system cannot find the file specified. (os error 2)",
    ]
    .map(String::from)
    .to_vec();
    let found = from_log_ids(&lines);
    let (_, hint) = found
        .iter()
        .find(|(id, _)| *id == LOG_GAME_PROGRAM_NOT_FOUND)
        .expect("a game program finding");
    assert_eq!(hint.fix, Some(FIX_GAME_FILES));
    assert!(hint.detail.contains("game_scarlett_master.exe"));
    // Another file not found is not this.
    let other = vec![
        r"Error: reading D:\x\vesper.toml".to_string(),
        "The system cannot find the file specified. (os error 2)".to_string(),
    ];
    assert!(!from_log_ids(&other)
        .iter()
        .any(|(id, _)| *id == LOG_GAME_PROGRAM_NOT_FOUND));
}

#[test]
fn larps_documented_crash_offsets_are_named() {
    assert_eq!(
        crate::runtime::log::crash_offset("larp: unhandled exception 0x80000003 at larp-image-b99f876b74d4a77f.dll+0x3E42541 on thread 7"),
        Some("3e42541".to_string())
    );
    assert_eq!(
        crate::runtime::log::crash_offset(
            "VIctory: unhandled exception at victory-image-0.dll+0x3e42541"
        ),
        None
    );
    for (offset, words) in [
        ("3e42541", "ttdb_graphics.ttpf"),
        ("247af2d", "resolution"),
        ("2219650", "Series S"),
        ("2237178", "appdata0.rpf"),
        ("2237320", "appdata0.rpf"),
        ("1ce6e13", ".rpf"),
        ("29defb1", ".rpf"),
        ("4dcbc9d", "Spatial sound"),
        ("2215c35", "watchdog"),
        ("23cf683", "watchdog"),
        ("3de5877", "restarted itself"),
        ("3de5d73", "restarted itself"),
        ("2426c2", "command queue"),
    ] {
        let line = format!(
            "larp: unhandled exception 0x80000003 at larp-image-b99f876b74d4a77f.dll+0x{offset}"
        );
        let found = from_log_ids(&[line]);
        let (id, finding) = &found[0];
        assert_eq!(*id, crate::runtime::problems::CRASH_ID, "{offset}");
        assert!(
            finding.title.contains(words) || finding.detail.contains(words),
            "{offset}: {finding:?}"
        );
        // Its own advice, not the switches'.
        assert!(
            !found.iter().any(|(id, _)| *id == LOG_UNHANDLED_EXCEPTION),
            "{offset}"
        );
    }
    // Another offset: the plain unhandled exception, with larp's line read like VIctory's.
    let other = from_log_ids(&[
        "larp: unhandled exception 0xc0000005 at larp-image-b99f876b74d4a77f.dll+0x123",
    ]);
    assert_eq!(other.len(), 1);
    assert_eq!(other[0].0, LOG_UNHANDLED_EXCEPTION);
    assert!(other[0].1.detail.contains("0xc0000005"));
}

#[test]
fn larps_water_target_stop_points_at_the_graphics_chip_and_memory() {
    let found = from_log_ids(&[
        "ERROR larp_gpu: WaterTarget: no host copy of the texture; stopping",
        "ERROR: larp.exe ended with exit code: 0xc0000409",
    ]);
    let (_, finding) = found
        .iter()
        .find(|(id, _)| *id == crate::runtime::problems::WATER_TARGET_ID)
        .expect("the water target finding");
    assert!(finding.detail.contains("High performance"));
    assert!(finding.detail.contains("Series S"));
}

#[test]
fn the_device_finding_says_what_each_runtime_gets() {
    // #448: larp was told Fix and verify lowers the render scale and turns on the memory
    // fixes, which its launch profile never passes.
    let lines = ["ERROR: larp.exe ended with exit code: 0x887a0005"];
    let device = |commit_fix, larp| {
        from_log_ids_in(
            &lines,
            LogContext {
                commit_fix,
                launch_profile: larp,
                ..LogContext::default()
            },
        )
        .into_iter()
        .find(|(id, f)| *id == LOG_DEVICE_REMOVED && f.fix != Some(FIX_DRIVER_PAGE))
        .expect("the device finding")
        .1
    };
    for (reach, larp) in [
        (CommitFix::Run, false),
        (CommitFix::VictoryNvidia, false),
        (CommitFix::SeriesS, true),
        (CommitFix::SeriesS, false),
        (CommitFix::Nothing, false),
    ] {
        let found = device(reach, larp);
        assert!(!found.detail.contains("memory fixes"), "{reach:?}");
        assert!(!found.detail.contains("driver page"), "{reach:?}");
        assert_eq!(
            found.detail.contains("lowers the render scale"),
            reach == CommitFix::Run,
            "{reach:?}: {}",
            found.detail
        );
        assert_eq!(
            found.detail.contains("turns on Series S"),
            reach != CommitFix::Nothing,
            "{reach:?}: {}",
            found.detail
        );
        assert_eq!(
            found.fix,
            (reach != CommitFix::Nothing).then_some(FIX_GRAPHICS_DEVICE),
            "{reach:?}"
        );
    }
    let larp = device(CommitFix::SeriesS, true);
    assert!(
        larp.detail.contains("Lower stream budget"),
        "{}",
        larp.detail
    );
    assert!(larp.detail.contains("do not reach larp"));
    assert!(!device(CommitFix::SeriesS, false)
        .detail
        .contains("stream budget"));
    assert!(device(CommitFix::VictoryNvidia, false)
        .detail
        .contains("8 GB graphics card fix"));
    // The driver page is Fix and verify's, never Play's: it is heavy, and says so.
    let driver = from_log_ids_in(&lines, LogContext::default())
        .into_iter()
        .find(|(_, f)| f.fix == Some(FIX_DRIVER_PAGE))
        .unwrap()
        .1;
    assert!(driver.heavy);
    assert!(driver.detail.starts_with("Fix and verify opens"));
}

#[test]
fn a_lost_device_under_larp_on_nvidia_names_the_shader_heap() {
    let lines = ["ERROR: larp.exe ended with exit code: 0x887a0005"];
    let heap = |context| {
        from_log_ids_in(&lines, context)
            .iter()
            .any(|(id, _)| *id == LOG_NVIDIA_SHADER_HEAP)
    };
    let larp_nvidia = LogContext {
        launch_profile: true,
        nvidia: true,
        ..LogContext::default()
    };
    assert!(heap(larp_nvidia));
    assert!(!heap(LogContext {
        nvidia: false,
        ..larp_nvidia
    }));
    assert!(!heap(LogContext {
        launch_profile: false,
        ..larp_nvidia
    }));
    let found = from_log_ids_in(&lines, larp_nvidia);
    let (_, finding) = found
        .iter()
        .find(|(id, _)| *id == LOG_NVIDIA_SHADER_HEAP)
        .unwrap();
    assert!(finding.detail.contains("nv-profile --mb 2048"));
    // The lost device is still named, with its fix.
    assert!(found.iter().any(|(id, _)| *id == LOG_DEVICE_REMOVED));
}

#[test]
fn leonidas_breakpoint_stop_is_named_too() {
    // #318, #332: Leonida Continued stopped on 0x80000003 two seconds in, its crash
    // reporter's upload refused after; the report said "known problems none".
    let lines = vec![
        "Leonida: unhandled exception 0x80000003 at leonida-image.dll+0x1dac734 (breakpoint cc)".to_string(),
        r"2026-12-02T14:03:34.489208Z  INFO title: BacktraceBreakpad:c:\code\xbox\breakpad\src\src\common\windows\http_upload.cc:292:Payload size: 23096504".to_string(),
        "2026-12-02T14:03:34.489969Z  INFO leonida_hle::modules::net: HTTP connection blocked destination=submit.backtrace.io:443".to_string(),
    ];
    let found = from_log_ids(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, LOG_UNHANDLED_EXCEPTION);
    // The crash reporter's lines alone are not the stop.
    assert!(from_log_ids(&lines[1..]).is_empty());
}

#[test]
fn an_exception_after_memory_ran_out_does_not_blame_the_switches() {
    // #329: ReVIctory ran out of memory, then hit an access violation.
    let oom = vec![
        "ERROR victory_gpu::heap: out of memory allocating a 268435456-byte heap hr=0x8007000e".to_string(),
        "VIctory: unhandled exception 0xc0000005 at victory-image-b99f876b74d4a77f.dll+0xa1fa8e (read 0x2b4fbef6a0: nothing mapped there)".to_string(),
    ];
    // #328: the device went away.
    let device = vec![
        "ERROR victory_gpu::device: DXGI_ERROR_DEVICE_REMOVED 0x887A0005".to_string(),
        oom[1].clone(),
    ];
    for lines in [&oom, &device] {
        let found = from_log_ids(lines);
        let (_, hint) = found
            .iter()
            .find(|(id, _)| *id == LOG_UNHANDLED_EXCEPTION)
            .expect("the exception is still named");
        assert!(
            !hint.detail.contains("clear the extra switches"),
            "{}",
            hint.detail
        );
        assert!(hint.detail.contains("not the cause"));
        assert!(
            found.iter().any(|(_, f)| f.fix.is_some()),
            "its fix is offered"
        );
    }
}

#[test]
fn switches_from_the_projects_own_script_are_not_to_be_cleared() {
    let lines = vec![
        "VIctory: unhandled exception 0x80000003 at victory-image-b99f876b74d4a77f.dll+0x1dac734"
            .to_string(),
    ];
    let found = from_log_in(
        &lines,
        LogContext {
            script_switches: true,
            ..LogContext::default()
        },
    );
    assert_eq!(found.len(), 1);
    assert!(!found[0].detail.contains("clear the extra switches"));
    assert!(found[0].detail.contains("project's maker"));
    // The player's own switches: clearing them is still the advice.
    assert!(from_log(&lines)[0]
        .detail
        .contains("clear the extra switches"));
}

#[test]
fn vespers_missing_title_dlls_say_the_copy_is_incomplete() {
    // #327: Vesper exits 1 on Series S, four of the package's DLLs not beside the program.
    let lines = vec![
        r"missing dlls   XboxBvhBuilder.dll, amd_fidelityfx_loader_xbox.dll, libHttpClient.GDK.dll, Bink2Scarlett.dll not in D:\Games\GTA6, and neither the host nor Vesper provides them: the package is incomplete; copy every file of the package next to the executable".to_string(),
        r"Error: the title's own DLLs are missing: XboxBvhBuilder.dll, amd_fidelityfx_loader_xbox.dll, libHttpClient.GDK.dll, Bink2Scarlett.dll not in D:\Games\GTA6, and neither the host nor Vesper provides them: the package is incomplete; copy every file of the package next to the executable (`--unimplemented zero` runs it anyway)".to_string(),
    ];
    let found = from_log_ids(&lines);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, LOG_TITLE_DLLS);
    let detail = &found[0].1.detail;
    for name in [
        "XboxBvhBuilder.dll",
        "amd_fidelityfx_loader_xbox.dll",
        "libHttpClient.GDK.dll",
        "Bink2Scarlett.dll",
    ] {
        assert!(detail.contains(name), "{detail}");
    }
    assert!(
        !detail.contains("GTA6"),
        "the folder is not named: {detail}"
    );
    assert!(detail.contains("Copy every file"));
    assert_eq!(found[0].1.fix, None);
    assert!(LOG_TITLE_DLLS.len() <= 64);
    assert_eq!(missing_title_dlls("XboxBvhBuilder.dll not found"), None);
}

#[test]
fn a_malformed_image_points_at_the_game_files() {
    let lines = vec!["error: malformed image: Unknown file magic".to_string()];
    let found = from_log(&lines);
    let hint = found
        .iter()
        .find(|f| f.title.contains("malformed image"))
        .expect("a malformed image finding");
    assert_eq!(hint.fix, None);
    assert!(hint.detail.contains("Copy the game files again"));
}

#[test]
fn a_program_must_name_both_agility_symbols() {
    let root = temp("exports");
    let exe = root.join("victory.exe");
    std::fs::write(&exe, b"MZ....D3D12SDKVersion\0....D3D12SDKPath\0").unwrap();
    assert!(exe_names_agility(&exe));
    std::fs::write(&exe, b"MZ....D3D12SDKVersion\0 no path symbol").unwrap();
    assert!(!exe_names_agility(&exe));
    std::fs::write(&exe, b"MZ....D3D12SDKVersionX\0....D3D12SDKPath").unwrap();
    assert!(!exe_names_agility(&exe));
    assert!(!exe_names_agility(&root.join("missing.exe")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn unused_agility_files_are_reported_as_a_build_problem() {
    let root = temp("unused");
    let exe = root.join("victory.exe");
    // Files are in place at the pinned hashes, but the program exports nothing.
    std::fs::write(&exe, b"MZ no agility exports").unwrap();
    let repo = root.join("repo");
    std::fs::create_dir_all(&repo).unwrap();
    // The project names its own files and hashes, so no Microsoft download is needed.
    let (core, layers) = (b"core".as_slice(), b"layers".as_slice());
    std::fs::write(
        repo.join("build.txt"),
        format!(
            "D3D12Core.dll\n{}\nd3d12SDKLayers.dll\n{}\n",
            sha256(core),
            sha256(layers)
        ),
    )
    .unwrap();
    let dest = root.join("D3D12");
    std::fs::create_dir_all(&dest).unwrap();
    std::fs::write(dest.join("D3D12Core.dll"), core).unwrap();
    std::fs::write(dest.join("d3d12SDKLayers.dll"), layers).unwrap();
    let log = vec!["host root signature refused".to_string()];
    let check = Check {
        exe: &exe,
        game_dir: &root,
        repo_dir: &repo,
        data: &root.join("data"),
        cache: &root.join("cache"),
        last_log: &log,
        switches: "",
        installed: true,
        game_ok: true,
        unplugged: false,
        slow: false,
        free_bytes: None,
        gpu: None,
        hardware: None,
        commit_fix: CommitFix::default(),
    };
    let found = preflight(&check);
    // The files pass, so the only Agility finding is the one from the log, and the
    // build finding explains why the files alone cannot fix it. The Agility checks
    // are Windows ones.
    assert_eq!(
        found.iter().any(|finding| finding.fix == Some(FIX_BUILD)
            && finding
                .title
                .contains("does not load the D3D12 Agility SDK")),
        cfg!(windows)
    );
    assert!(!preflight(&check)
        .iter()
        .any(|f| f.title.contains("missing or not the expected")));
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn a_shipped_known_problem_is_a_suggestion_without_a_fix() {
    let root = temp("manifest");
    // The folder is named as a project's repo folder (owner_victory), so the entry applies.
    let repo = root.join("owner_victory");
    std::fs::create_dir_all(repo.join("data")).unwrap();
    std::fs::create_dir_all(repo.join("cache")).unwrap();
    let exe = repo.join("victory.exe");
    std::fs::write(&exe, b"exe").unwrap();
    let log = vec!["frame 3: black surface on the roof".to_string()];
    let run = |switches: &str, last_log: &[String]| {
        let check = Check {
            exe: &exe,
            game_dir: &repo,
            repo_dir: &repo,
            data: &repo.join("data"),
            cache: &repo.join("cache"),
            last_log,
            switches,
            installed: true,
            game_ok: true,
            unplugged: false,
            slow: false,
            free_bytes: None,
            gpu: Some("nvidia"),
            hardware: None,
            commit_fix: CommitFix::default(),
        };
        preflight(&check)
    };
    // (fix, heavy, data, detail) of each suggestion for the shipped entry.
    let named = |found: &[Finding]| {
        found
            .iter()
            .filter(|f| f.title.contains("Black or incorrect surfaces"))
            .map(|f| (f.fix, f.heavy, f.data.clone(), f.detail.clone()))
            .collect::<Vec<_>>()
    };

    let found = named(&run("", &log));
    assert_eq!(found.len(), 1, "one suggestion for the matching log");
    let (fix, heavy, data, detail) = &found[0];
    assert_eq!(*fix, None, "never applied by the launcher");
    assert!(!heavy);
    assert!(data.is_none());
    assert!(detail.contains("VICTORY_INPLACE=1"));
    assert!(detail.contains("Source: "), "{detail}");
    assert!(detail.contains("reported in a single run"));

    // Without the symptom in the last output, or with the switch already set, nothing shows.
    assert!(named(&run("", &[])).is_empty());
    assert!(named(&run("VICTORY_INPLACE=0", &log)).is_empty());
    std::fs::remove_dir_all(root).unwrap();
}
