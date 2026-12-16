// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! A project's shell env presets (`scripts/*-env*.sh`), read as data for a Windows build that
//! runs through Proton or Wine on Linux. The scripts are never run: only plain assignments
//! (`KEY=value`, `KEY='value'`, `KEY="value"`, with or without `export`) are taken, and a
//! line that would need a shell to mean anything (`$(...)`, backticks, `;`, a variable other
//! than `$PWD`) is skipped. One include is understood: `. ./scripts/<other>.sh` (or `source`)
//! naming another preset in the same folder, read by the same rules (the small-card preset
//! of victory-linux reads the main one, then changes the resolution).

use std::path::{Path, PathBuf};

/// What a Windows build needs from Wine when the project has no preset: vkd3d-proton, DXVK
/// and Microsoft's d3dcompiler_47.dll instead of Wine's own, and the vkd3d-proton options the
/// VIctory runtime needs. Quiet Wine.
pub(crate) const DEFAULTS: &[(&str, &str)] = &[
    (
        "WINEDLLOVERRIDES",
        "d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n",
    ),
    ("VKD3D_CONFIG", "descriptor_heap,pipeline_library_app_cache"),
    ("WINEDEBUG", "-all"),
];

/// Below this much video memory the small-card preset (a name with `8gb`) is picked.
const SMALL_CARD_GB: f64 = 12.0;

/// Names a preset may not set: the system's own, and what the launcher sets for the runner.
const NOT_FROM_A_PRESET: &[&str] = &[
    "PATH",
    "HOME",
    "USER",
    "LD_PRELOAD",
    "LD_LIBRARY_PATH",
    "WINEPREFIX",
    "STEAM_COMPAT_DATA_PATH",
    "STEAM_COMPAT_CLIENT_INSTALL_PATH",
];

/// How many includes deep a preset is followed.
const MAX_INCLUDES: usize = 3;

/// The preset scripts in `dir` (a project's `scripts` folder): `*.sh` files whose name has
/// `-env`, sorted by name with numbers compared as numbers.
pub(crate) fn presets_in(dir: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.is_file())
        .filter(|path| {
            let name = file_name(path).to_ascii_lowercase();
            name.ends_with(".sh") && name.contains("-env")
        })
        .collect();
    found.sort_by_key(|path| natural_key(&file_name(path)));
    found
}

/// The preset for this card: the newest small-card one (a name with `8gb`) when the card has
/// less than 12 GB of video memory or the launcher does not know, else the newest main one.
/// The other kind when only that one exists.
pub(crate) fn pick(presets: &[PathBuf], vram_gb: Option<f64>) -> Option<&PathBuf> {
    let small = |path: &&PathBuf| file_name(path).to_ascii_lowercase().contains("8gb");
    let smalls: Vec<&PathBuf> = presets.iter().filter(small).collect();
    let mains: Vec<&PathBuf> = presets.iter().filter(|preset| !small(preset)).collect();
    let want_small = vram_gb.is_none_or(|vram| vram < SMALL_CARD_GB);
    let (first, second) = if want_small {
        (smalls, mains)
    } else {
        (mains, smalls)
    };
    first.last().or(second.last()).copied()
}

/// The variables `script` sets, in order, read from its text; `root` is what `$PWD` means
/// (the folder the README sources it from: the project's root).
pub(crate) fn read(script: &Path, root: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    read_into(script, root, 0, &mut out);
    out
}

fn read_into(script: &Path, root: &Path, depth: usize, out: &mut Vec<(String, String)>) {
    let Ok(text) = std::fs::read_to_string(script) else {
        return;
    };
    for line in text.lines() {
        if let Some(other) = include(line) {
            // Only a preset beside this one: no other folder, no climbing out.
            let sibling = script.parent().map(|dir| dir.join(&other));
            if let Some(sibling) = sibling.filter(|found| found.is_file() && depth < MAX_INCLUDES) {
                read_into(&sibling, root, depth + 1, out);
            }
            continue;
        }
        if let Some((key, value)) = assignment(line, root) {
            out.retain(|(name, _)| *name != key);
            out.push((key, value));
        }
    }
}

/// The file name a `. ./scripts/x.sh` or `source scripts/x.sh` line reads, when it names a
/// plain `.sh` file in the scripts folder.
fn include(line: &str) -> Option<String> {
    let line = line.trim();
    let rest = line
        .strip_prefix(". ")
        .or_else(|| line.strip_prefix("source "))?
        .trim();
    let rest = rest.trim_matches(|character| character == '"' || character == '\'');
    let name = rest
        .strip_prefix("./scripts/")
        .or_else(|| rest.strip_prefix("scripts/"))
        .or_else(|| rest.strip_prefix("./"))
        .unwrap_or(rest);
    let plain = name.ends_with(".sh")
        && name.chars().all(|character| {
            character.is_ascii_alphanumeric() || matches!(character, '-' | '_' | '.')
        })
        && !name.starts_with('.');
    plain.then(|| name.to_string())
}

/// `KEY=value` as (key, value), when the line is a plain assignment; None for anything else.
fn assignment(line: &str, root: &Path) -> Option<(String, String)> {
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return None;
    }
    let line = line.strip_prefix("export ").map_or(line, str::trim_start);
    let (key, rest) = line.split_once('=')?;
    let mut chars = key.chars();
    let first = chars.next()?;
    if !(first.is_ascii_alphabetic() || first == '_')
        || !chars.all(|character| character.is_ascii_alphanumeric() || character == '_')
        || NOT_FROM_A_PRESET.contains(&key)
    {
        return None;
    }
    let (value, after) = value(rest, root)?;
    let after = after.trim_start();
    if !(after.is_empty() || after.starts_with('#')) {
        return None;
    }
    Some((key.to_string(), value))
}

/// The value at the start of `rest` and what follows it; None when it needs a shell.
fn value<'a>(rest: &'a str, root: &Path) -> Option<(String, &'a str)> {
    if let Some(inner) = rest.strip_prefix('\'') {
        let end = inner.find('\'')?;
        return Some((inner[..end].to_string(), &inner[end + 1..]));
    }
    if let Some(inner) = rest.strip_prefix('"') {
        let mut out = String::new();
        let mut chars = inner.char_indices();
        while let Some((at, character)) = chars.next() {
            match character {
                '"' => return Some((out, &inner[at + 1..])),
                '`' => return None,
                '\\' => out.push(chars.next()?.1),
                '$' => {
                    let tail = &inner[at..];
                    let name = ["${PWD}", "$PWD"]
                        .into_iter()
                        .find(|name| tail.starts_with(name))?;
                    // `$PWDX` is another variable.
                    let next = tail[name.len()..].chars().next();
                    if next.is_some_and(|character| {
                        character.is_ascii_alphanumeric() || character == '_'
                    }) {
                        return None;
                    }
                    out.push_str(&root.to_string_lossy());
                    for _ in 1..name.len() {
                        chars.next();
                    }
                }
                _ => out.push(character),
            }
        }
        return None;
    }
    let end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let word = &rest[..end];
    let shell = |character: char| {
        matches!(
            character,
            '$' | '`' | ';' | '(' | ')' | '|' | '&' | '<' | '>' | '\'' | '"' | '\\' | '*' | '?'
        )
    };
    if word.contains(shell) {
        return None;
    }
    Some((word.to_string(), &rest[end..]))
}

/// The environment a Windows build gets through the runner: [`DEFAULTS`], then the project's
/// preset for this card (when it has one) over them. Looked for in each of `roots`'
/// `scripts` folder, the first that has presets winning; also says which preset was read.
pub(crate) fn for_build(
    roots: &[&Path],
    vram_gb: Option<f64>,
) -> (Vec<(String, String)>, Option<PathBuf>) {
    let mut vars: Vec<(String, String)> = DEFAULTS
        .iter()
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect();
    for root in roots {
        let presets = presets_in(&root.join("scripts"));
        let Some(preset) = pick(&presets, vram_gb) else {
            continue;
        };
        for (key, value) in read(preset, root) {
            vars.retain(|(name, _)| *name != key);
            vars.push((key, value));
        }
        return (vars, Some(preset.clone()));
    }
    (vars, None)
}

/// Sets each of `vars` on `command` that neither `command` already sets (the launcher's and the player's
/// own switches) nor `outside` says the player set where the launcher was started.
pub(crate) fn fill(
    command: &mut std::process::Command,
    vars: &[(String, String)],
    outside: impl Fn(&str) -> bool,
) {
    for (key, value) in vars {
        let set = command.get_envs().any(|(name, _)| name == key.as_str());
        if !set && !outside(key) {
            command.env(key, value);
        }
    }
}

/// On a laptop with two cards, what makes Vulkan (vkd3d-proton) draw on the discrete one:
/// NVIDIA's render offload when one of them is NVIDIA's, else Mesa's `DRI_PRIME`. Nothing
/// with one card. `vendors`: each card's maker (known_problems.rs's `Hardware`).
pub(crate) fn offload(vendors: &[Option<&str>]) -> &'static [(&'static str, &'static str)] {
    if vendors.len() < 2 {
        return &[];
    }
    if vendors.contains(&Some("nvidia")) {
        &[
            ("__NV_PRIME_RENDER_OFFLOAD", "1"),
            ("__VK_LAYER_NV_optimus", "NVIDIA_only"),
            ("__GLX_VENDOR_LIBRARY_NAME", "nvidia"),
        ]
    } else {
        &[("DRI_PRIME", "1")]
    }
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// A sort key that compares the numbers in a name as numbers (`next9` before `next16`).
pub(crate) fn natural_key(name: &str) -> Vec<(u64, String)> {
    let mut key = Vec::new();
    let mut digits = String::new();
    let mut text = String::new();
    for character in name.chars() {
        if character.is_ascii_digit() {
            if !text.is_empty() {
                key.push((0, std::mem::take(&mut text)));
            }
            digits.push(character);
        } else {
            if !digits.is_empty() {
                key.push((digits.parse().unwrap_or(u64::MAX), String::new()));
                digits.clear();
            }
            text.push(character.to_ascii_lowercase());
        }
    }
    if !digits.is_empty() {
        key.push((digits.parse().unwrap_or(u64::MAX), String::new()));
    }
    if !text.is_empty() {
        key.push((0, text));
    }
    key
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("vil-env-preset-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("scripts")).unwrap();
        dir
    }

    fn get<'a>(vars: &'a [(String, String)], key: &str) -> Option<&'a str> {
        vars.iter()
            .find(|(name, _)| name == key)
            .map(|(_, value)| value.as_str())
    }

    #[test]
    fn plain_assignments_are_read_and_the_rest_is_skipped() {
        let root = Path::new("/home/me/victory-linux");
        let read = |line: &str| assignment(line, root);
        assert_eq!(
            read("WINEDLLOVERRIDES='d3d12=n;d3d12core=n'"),
            Some(("WINEDLLOVERRIDES".into(), "d3d12=n;d3d12core=n".into()))
        );
        assert_eq!(
            read("VICTORY_RENDER_SCALE=1.0"),
            Some(("VICTORY_RENDER_SCALE".into(), "1.0".into()))
        );
        assert_eq!(
            read("export VICTORY_X=1"),
            Some(("VICTORY_X".into(), "1".into()))
        );
        assert_eq!(
            read("  VICTORY_X=1   # a note"),
            Some(("VICTORY_X".into(), "1".into()))
        );
        assert_eq!(
            read("VICTORY_EMPTY="),
            Some(("VICTORY_EMPTY".into(), String::new()))
        );
        assert_eq!(
            read("VICTORY_AMBIENT_KEY=\"0.18:6:room\""),
            Some(("VICTORY_AMBIENT_KEY".into(), "0.18:6:room".into()))
        );
        assert_eq!(
            read("VICTORY_DENY_PIPELINES_FILE=\"$PWD/scripts/deny.txt\""),
            Some((
                "VICTORY_DENY_PIPELINES_FILE".into(),
                format!("{}/scripts/deny.txt", root.display())
            ))
        );
        assert_eq!(
            read("VICTORY_F=\"${PWD}/x\""),
            Some(("VICTORY_F".into(), format!("{}/x", root.display())))
        );
        // Comments, blank lines and commands.
        for skipped in [
            "",
            "   ",
            "# VICTORY_X=1",
            "set -a",
            "echo hi",
            "VICTORY_X=$(whoami)",
            "VICTORY_X=`whoami`",
            "VICTORY_X=\"`whoami`\"",
            "VICTORY_X=\"$(whoami)\"",
            "VICTORY_X=1; rm -rf /",
            "VICTORY_X=1 ; echo",
            "VICTORY_X=$HOME/x",
            "VICTORY_X=\"$HOME/x\"",
            "VICTORY_X=\"$PWDX\"",
            "VICTORY_X=a|b",
            "VICTORY_X='unclosed",
            "VICTORY_X=\"unclosed",
            "VICTORY_X='a' extra",
            "1BAD=1",
            "BAD-NAME=1",
            "LD_PRELOAD=/tmp/x.so",
            "PATH=/tmp",
            "WINEPREFIX=/tmp/p",
            "if [ x ]; then",
        ] {
            assert_eq!(read(skipped), None, "{skipped:?}");
        }
        // A `;` inside quotes is part of the value.
        assert_eq!(
            read("VICTORY_LEAVE_OUT='02384a60fda6f2d0,731a39171b568298'"),
            Some((
                "VICTORY_LEAVE_OUT".into(),
                "02384a60fda6f2d0,731a39171b568298".into()
            ))
        );
    }

    #[test]
    fn includes_name_only_a_preset_beside_it() {
        assert_eq!(
            include(". ./scripts/next16-env.sh"),
            Some("next16-env.sh".into())
        );
        assert_eq!(
            include("source scripts/next16-env.sh"),
            Some("next16-env.sh".into())
        );
        assert_eq!(include(". \"./scripts/a-env.sh\""), Some("a-env.sh".into()));
        assert_eq!(include(". ../evil.sh"), None);
        assert_eq!(include(". /etc/profile"), None);
        assert_eq!(include(". ./scripts/x.sh; rm -rf /"), None);
        assert_eq!(include("VICTORY_X=1"), None);
    }

    #[test]
    fn the_small_card_preset_is_picked_below_12_gb() {
        let script = |name: &str| PathBuf::from(format!("/r/scripts/{name}"));
        let presets = vec![
            script("next15-env.sh"),
            script("next16-env-8gb.sh"),
            script("next16-env.sh"),
        ];
        assert_eq!(
            pick(&presets, Some(6.0)),
            Some(&script("next16-env-8gb.sh"))
        );
        assert_eq!(pick(&presets, None), Some(&script("next16-env-8gb.sh")));
        assert_eq!(pick(&presets, Some(12.0)), Some(&script("next16-env.sh")));
        assert_eq!(pick(&presets, Some(24.0)), Some(&script("next16-env.sh")));
        // Only one kind: that one.
        assert_eq!(
            pick(&presets[..1], Some(6.0)),
            Some(&script("next15-env.sh"))
        );
        assert_eq!(
            pick(&[script("a-env-8gb.sh")], Some(16.0)),
            Some(&script("a-env-8gb.sh"))
        );
        assert_eq!(pick(&[], Some(16.0)), None);
    }

    #[test]
    fn presets_are_found_and_sorted_by_number() {
        let root = temp("found");
        let scripts = root.join("scripts");
        for name in [
            "next9-env.sh",
            "next16-env.sh",
            "run-linux.sh",
            "next16-env-8gb.sh",
            "notes.txt",
        ] {
            std::fs::write(scripts.join(name), "").unwrap();
        }
        let names: Vec<String> = presets_in(&scripts)
            .iter()
            .map(|preset| file_name(preset))
            .collect();
        assert_eq!(
            names,
            ["next9-env.sh", "next16-env-8gb.sh", "next16-env.sh"]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_small_card_preset_reads_the_main_one_then_changes_it() {
        let root = temp("include");
        let scripts = root.join("scripts");
        std::fs::write(
            scripts.join("next16-env.sh"),
            "# The 12 GB preset.\n\
             WINEDLLOVERRIDES='d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n'\n\
             VKD3D_DISABLE_EXTENSIONS='VK_NV_raw_access_chains'\n\
             VICTORY_RENDER_SCALE=1.0\n\
             VICTORY_DENY_PIPELINES_FILE=\"$PWD/scripts/deny.txt\"\n\
             echo not this\n",
        )
        .unwrap();
        std::fs::write(
            scripts.join("next16-env-8gb.sh"),
            "# Smaller cards.\n. ./scripts/next16-env.sh\n\nVICTORY_RENDER_SCALE=0.667\n",
        )
        .unwrap();
        let (small, preset) = for_build(&[&root], Some(6.0));
        assert_eq!(preset, Some(scripts.join("next16-env-8gb.sh")));
        assert_eq!(get(&small, "VICTORY_RENDER_SCALE"), Some("0.667"));
        assert_eq!(
            get(&small, "VKD3D_DISABLE_EXTENSIONS"),
            Some("VK_NV_raw_access_chains")
        );
        assert_eq!(
            get(&small, "VICTORY_DENY_PIPELINES_FILE"),
            Some(format!("{}/scripts/deny.txt", root.display()).as_str())
        );
        // The defaults stay under the preset's own lines.
        assert_eq!(get(&small, "WINEDEBUG"), Some("-all"));
        assert_eq!(
            small
                .iter()
                .filter(|(key, _)| key == "VICTORY_RENDER_SCALE")
                .count(),
            1
        );
        let (big, _) = for_build(&[&root], Some(16.0));
        assert_eq!(get(&big, "VICTORY_RENDER_SCALE"), Some("1.0"));
        // A preset that includes itself ends.
        std::fs::write(
            scripts.join("loop-env.sh"),
            ". ./scripts/loop-env.sh\nVICTORY_L=1\n",
        )
        .unwrap();
        assert_eq!(
            read(&scripts.join("loop-env.sh"), &root),
            [("VICTORY_L".into(), "1".into())]
        );
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn without_a_preset_the_defaults_apply() {
        let root = temp("none");
        let (vars, preset) = for_build(&[&root, Path::new("/no/such/place")], Some(8.0));
        assert_eq!(preset, None);
        assert_eq!(
            get(&vars, "WINEDLLOVERRIDES"),
            Some("d3d12=n;d3d12core=n;dxgi=n;d3d11=n;d3dcompiler_47=n")
        );
        assert_eq!(
            get(&vars, "VKD3D_CONFIG"),
            Some("descriptor_heap,pipeline_library_app_cache")
        );
        assert_eq!(get(&vars, "WINEDEBUG"), Some("-all"));
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn numbers_sort_as_numbers() {
        let mut names = vec![
            "GE-Proton10-3",
            "GE-Proton9-27",
            "GE-Proton10-25",
            "GE-Proton11-14",
        ];
        names.sort_by_key(|name| natural_key(name));
        assert_eq!(
            names,
            [
                "GE-Proton9-27",
                "GE-Proton10-3",
                "GE-Proton10-25",
                "GE-Proton11-14"
            ]
        );
    }

    #[test]
    fn the_launchers_and_the_players_own_settings_win() {
        let mut command = std::process::Command::new("victory.exe");
        command.env("VICTORY_RENDER_SCALE", "0.5");
        let vars: Vec<(String, String)> = [
            ("VICTORY_RENDER_SCALE", "1.0"),
            ("WINEDEBUG", "-all"),
            ("VKD3D_CONFIG", "descriptor_heap"),
        ]
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect();
        // The player started the launcher with their own WINEDEBUG.
        fill(&mut command, &vars, |key| key == "WINEDEBUG");
        let env = |name: &str| {
            command
                .get_envs()
                .find(|(key, _)| *key == name)
                .and_then(|(_, value)| value)
                .map(|value| value.to_string_lossy().into_owned())
        };
        assert_eq!(env("VICTORY_RENDER_SCALE").as_deref(), Some("0.5"));
        assert_eq!(env("WINEDEBUG"), None);
        assert_eq!(env("VKD3D_CONFIG").as_deref(), Some("descriptor_heap"));
    }

    #[test]
    fn a_laptop_with_two_cards_draws_on_the_discrete_one() {
        assert!(offload(&[Some("nvidia")]).is_empty());
        let nvidia = offload(&[Some("nvidia"), Some("intel")]);
        assert!(nvidia.contains(&("__NV_PRIME_RENDER_OFFLOAD", "1")));
        assert!(nvidia.contains(&("__VK_LAYER_NV_optimus", "NVIDIA_only")));
        assert_eq!(
            offload(&[Some("intel"), Some("amd")]),
            &[("DRI_PRIME", "1")]
        );
    }
}
