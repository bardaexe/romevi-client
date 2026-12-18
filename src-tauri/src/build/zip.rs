// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

/// The most a ZIP may unpack to, in bytes.
const MAX_EXPANDED_BYTES: u64 = 8 * 1024 * 1024 * 1024;
/// The most entries a ZIP may hold.
const MAX_ENTRIES: usize = 50_000;
/// A path of at most this many parts is at the top or one folder down.
const NEAR_TOP_PARTS: usize = 2;
/// The largest script read for the program it starts, in bytes.
const MAX_SCRIPT_BYTES: u64 = 128 * 1024;
/// The shortest project name looked for in a program's name.
const MIN_NAME_LEN: usize = 3;
/// The shortest word of a project's name looked for in a program's name.
const MIN_WORD_LEN: usize = 4;

/// Whether `part` is a safe file or folder name on every system.
pub(crate) fn valid_component(part: &str) -> bool {
    let stem = part
        .split('.')
        .next()
        .unwrap_or("")
        .trim_end()
        .to_ascii_uppercase();
    !part.is_empty()
        && part != "."
        && part != ".."
        && !part.ends_with([' ', '.'])
        && !part
            .chars()
            .any(|ch| ch.is_control() || "<>:\"/\\|?*".contains(ch))
        && !matches!(
            stem.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        )
        && !stem
            .strip_prefix("COM")
            .or_else(|| stem.strip_prefix("LPT"))
            .is_some_and(|number| {
                matches!(
                    number,
                    "0" | "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
                )
            })
}

/// The parts of a ZIP entry's path; `None` when it would leave the folder it unpacks into.
///
/// Windows' own ZIP tools (PowerShell 5's `Compress-Archive`, #380) write `\` between folders,
/// so both slashes separate; `.` parts (`./game.exe`) and a folder's closing slash are dropped.
/// A path from the root (`/etc`, `\\server`), a drive letter (`C:`), a `..` part or a name
/// Windows can't hold is refused. The ZIP's own top folder (`./`) has no parts.
pub(crate) fn entry_parts(name: &str) -> Option<Vec<&str>> {
    let mut parts = Vec::new();
    for (index, part) in name.split(['/', '\\']).enumerate() {
        // A leading empty part is a path from the root: never safe.
        if part == "." || (index > 0 && part.is_empty()) {
            continue;
        }
        if !valid_component(part) {
            return None;
        }
        parts.push(part);
    }
    Some(parts)
}

/// What a ZIP holds: a program to run, or a source tree (a Cargo workspace) to build.
#[derive(Debug, PartialEq)]
pub enum Extracted {
    Program(PathBuf),
    Source,
}

/// Unpacks `input` into `destination`. `names` are the project's names (its repo, its title,
/// the download's name): among several programs, the one named like them is the one to run.
pub fn extract(input: &Path, destination: &Path, names: &[&str]) -> Result<Extracted, String> {
    let file = File::open(input).map_err(|error| error.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|error| error.to_string())?;
    fs::create_dir(destination).map_err(|error| error.to_string())?;
    let result = extract_contents(&mut zip, destination, names);
    if result.is_err() {
        let _ = fs::remove_dir_all(destination);
    }
    result.map_err(|error| error.to_string())
}

fn extract_contents(
    zip: &mut zip::ZipArchive<File>,
    destination: &Path,
    names: &[&str],
) -> io::Result<Extracted> {
    if zip.len() > MAX_ENTRIES {
        return Err(io::Error::other(msg_str!(
            "The build ZIP contains too many entries."
        )));
    }
    let mut remaining = MAX_EXPANDED_BYTES;
    let mut executables = Vec::new();
    let mut bundles = Vec::new();
    // Start scripts at the top or one folder down: read (never run) for the program they start.
    let mut scripts = Vec::new();
    // A Cargo.toml at the top or one folder down: the ZIP holds a source tree.
    let mut manifest = false;
    for index in 0..zip.len() {
        let mut entry = zip.by_index(index)?;
        let raw = entry.name()?.into_owned();
        let parts = match entry_parts(&raw) {
            Some(parts) if !parts.is_empty() => parts,
            // `./`: the folder everything unpacks into.
            Some(_) if entry.is_dir() => continue,
            _ => {
                let entry: String = raw.chars().filter(|ch| !ch.is_control()).collect();
                return Err(io::Error::other(msg!(
                    "The build ZIP contains an unsafe file path: {entry}"
                )));
            }
        };
        let name = parts.join("/");
        let relative: PathBuf = parts.iter().collect();
        let output = destination.join(&relative);
        if relative
            .file_name()
            .is_some_and(|file| file == "Cargo.toml")
            && relative.components().count() <= NEAR_TOP_PARTS
        {
            manifest = true;
        }
        if entry.is_symlink() {
            // macOS bundles carry symlinks; they are recreated where the system has them.
            let mut target = String::new();
            io::Read::read_to_string(&mut entry, &mut target)?;
            let target = target.trim();
            if target.is_empty()
                || target.starts_with('/')
                || !target.split('/').all(valid_component)
            {
                return Err(io::Error::other(msg_str!(
                    "The build ZIP contains an unsafe symbolic link."
                )));
            }
            fs::create_dir_all(output.parent().expect("a link has a parent"))?;
            #[cfg(unix)]
            std::os::unix::fs::symlink(target, &output)?;
            continue;
        }
        if entry.is_dir() {
            if name.ends_with(".app") {
                bundles.push(relative.clone());
            }
            fs::create_dir_all(output)?;
            continue;
        }
        if entry.size() > remaining {
            return Err(io::Error::other(msg_str!(
                "The extracted build exceeds 8 GiB."
            )));
        }
        fs::create_dir_all(output.parent().expect("extracted file has a parent"))?;
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&output)?;
        let written = io::copy(&mut io::Read::take(&mut entry, remaining + 1), &mut file)?;
        remaining = remaining
            .checked_sub(written)
            .ok_or_else(|| io::Error::other(msg_str!("The extracted build exceeds 8 GiB.")))?;
        // A program: a Windows exe, a Mach-O binary or a script. Libraries (dlls, dylibs) start
        // like programs but are not run (#350: scarlett-layer's `scarlett_hook.dll`), and are
        // not even read for their first bytes.
        let extension = relative
            .extension()
            .map(|ext| ext.to_string_lossy().to_ascii_lowercase());
        let library = extension
            .as_deref()
            .is_some_and(|ext| LIBRARY_EXTENSIONS.contains(&ext));
        let executable = extension.as_deref() == Some("exe")
            || (!library
                && crate::platform::binary_kind(&output) != crate::platform::Binary::Unknown);
        if executable {
            crate::platform::make_executable(&output);
            executables.push(relative);
        } else if relative.components().count() <= NEAR_TOP_PARTS
            && relative.extension().is_some_and(|ext| {
                ext.eq_ignore_ascii_case("cmd") || ext.eq_ignore_ascii_case("bat")
            })
        {
            scripts.push(relative);
        }
    }
    // Apple's quarantine would block a freshly unpacked game on first start.
    crate::platform::clear_quarantine(destination);
    let mut victory = executables.iter().filter(|path| is_victory(path));
    // A release's folder of programs (its tools and tests beside it): the one named like the
    // project, else the one its own start script runs, else the one sharing a word with the
    // project's name, when that settles it.
    let named = (!manifest && executables.len() > 1)
        .then(|| {
            main_program(&executables, names)
                .or_else(|| started_by_script(destination, &scripts, &executables))
                .or_else(|| sharing_a_word(&executables, names))
        })
        .flatten();
    let chosen = match (
        victory.next(),
        victory.next(),
        executables.as_slice(),
        named,
    ) {
        (Some(exe), None, _, _) => Ok(Extracted::Program(exe.clone())),
        // A lone program that is not victory, in a source tree, is one of its scripts (a git
        // hook): the tree is built, not that script run.
        (None, None, [exe], _) if !manifest => Ok(Extracted::Program(exe.clone())),
        (None, None, [], _) if bundles.len() == 1 => Ok(Extracted::Program(bundles[0].clone())),
        (None, None, _, Some(exe)) => Ok(Extracted::Program(exe)),
        // A source tree has its own scripts (git hooks, build helpers) that look like
        // programs; it is built rather than run, so it is not refused for them.
        _ if manifest => Ok(Extracted::Source),
        (None, None, [], _) if bundles.is_empty() => {
            Err(io::Error::other(msg_str!("The ZIP contains no program.")))
        }
        (None, None, [], _) => Err(io::Error::other(msg_str!(
            "The ZIP contains multiple possible launch programs."
        ))),
        _ => Err(io::Error::other(msg_str!(
            "The ZIP contains multiple possible launch executables."
        ))),
    }?;
    if let Extracted::Program(exe) = &chosen {
        // Bundles keep their own inner permissions; a lone binary is made runnable.
        crate::platform::make_executable(&destination.join(exe));
    }
    Ok(chosen)
}

/// Libraries a program loads: never the program to start.
const LIBRARY_EXTENSIONS: &[&str] = &["dll", "dylib", "so", "sys", "ocx"];

/// Words in a program's name that make it a tool shipped beside the game, not the game: tests,
/// updaters, crash reporters, setups and uninstallers, runtimes' installers.
const TOOL_WORDS: &[&str] = &[
    "test",
    "tests",
    "unittest",
    "bench",
    "benchmark",
    "updater",
    "update",
    "crash",
    "crashpad",
    "crashhandler",
    "crashreporter",
    "reporter",
    "helper",
    "setup",
    "install",
    "installer",
    "uninstall",
    "uninstaller",
    "redist",
    "vcredist",
    "dxsetup",
    "elevate",
    "server",
    "dedicated",
];

/// Words that end the product's name in a download's or folder's name: its version, system,
/// architecture or kind (`OpenScarlett-v0.6.0-alpha-win64` is `openscarlett`).
const NAME_ENDS: &[&str] = &[
    "win", "windows", "win32", "win64", "x64", "x86", "amd64", "arm64", "portable", "setup",
    "release", "build", "alpha", "beta",
];

/// The lower-case words of a name, split at anything not a letter or digit and where a
/// capital follows a small letter (`OpenScarlettLauncher` is `open`, `scarlett`, `launcher`).
fn name_words(name: &str) -> Vec<String> {
    let mut words = vec![String::new()];
    let mut previous_lower = false;
    for character in name.chars() {
        if !character.is_ascii_alphanumeric() {
            words.push(String::new());
            previous_lower = false;
            continue;
        }
        if character.is_ascii_uppercase() && previous_lower {
            words.push(String::new());
        }
        previous_lower = character.is_ascii_lowercase() || character.is_ascii_digit();
        words
            .last_mut()
            .expect("never empty")
            .push(character.to_ascii_lowercase());
    }
    words.retain(|word| !word.is_empty());
    words
}

/// Whether a word of a name is where its version or system starts (`v0`, `1`, `win64`).
fn ends_name(word: &str) -> bool {
    let versioned = word.starts_with(|c: char| c.is_ascii_digit())
        || (word.starts_with('v') && word[1..].starts_with(|c: char| c.is_ascii_digit()));
    versioned || NAME_ENDS.contains(&word)
}

/// A project name squashed to its letters and digits, without a version or system after it.
fn product(name: &str) -> String {
    name.split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .take_while(|word| !ends_name(word))
        .collect()
}

/// A program's file name without its extension.
fn stem(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Whether a program is a tool shipped beside the game (see [`TOOL_WORDS`]).
fn is_tool(path: &Path) -> bool {
    // Inno Setup's uninstaller is `unins000`.
    name_words(&stem(path))
        .iter()
        .any(|word| TOOL_WORDS.contains(&word.as_str()) || word.starts_with("unins"))
}

/// The program to start among several in a release (`executables`, relative to its top):
/// tools (tests, updaters, crash reporters, uninstallers) are left out; of the rest, those
/// named like the project (`names`) win; then the least deep; then a front end
/// (`OpenScarlettLauncher.exe` over the bare `openscarlett.exe`, a command-line tool); then the
/// one named exactly like the project. None when that still leaves more than one.
pub(crate) fn main_program(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    let names: Vec<String> = names
        .iter()
        .map(|name| product(name))
        .filter(|name| name.len() >= MIN_NAME_LEN)
        .collect();
    let programs: Vec<&PathBuf> = executables.iter().filter(|path| !is_tool(path)).collect();
    if let [only] = programs.as_slice() {
        return Some((*only).clone());
    }
    let squashed = |path: &PathBuf| -> String {
        stem(path)
            .chars()
            .filter(char::is_ascii_alphanumeric)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let named: Vec<&PathBuf> = programs
        .iter()
        .copied()
        .filter(|path| {
            let squashed = squashed(path);
            names.iter().any(|name| squashed.contains(name.as_str()))
        })
        .collect();
    if named.is_empty() {
        return None;
    }
    let rank = |path: &PathBuf| {
        let words = name_words(&stem(path));
        let front_end = words
            .iter()
            .any(|word| matches!(word.as_str(), "launcher" | "gui" | "frontend"));
        let exact = names.contains(&squashed(path));
        (path.components().count(), !front_end, !exact)
    };
    let best = named.iter().map(|path| rank(path)).min()?;
    match named
        .iter()
        .filter(|path| rank(path) == best)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [only] => Some((**only).clone()),
        _ => None,
    }
}

/// The one program a release's own start scripts (`.cmd`, `.bat`, at its top or one folder down)
/// run, relative to its top (#349, #351: AnyXboxSeries' `Start-SignalRun.cmd` starts
/// `bin\wsx_bootstrap.exe`, beside `bin\wsx_graphics_probe.exe`). The scripts are read, never
/// run. None when they name none of its programs, or several.
fn started_by_script(
    destination: &Path,
    scripts: &[PathBuf],
    executables: &[PathBuf],
) -> Option<PathBuf> {
    let key = |path: &Path| {
        path.to_string_lossy()
            .replace('\\', "/")
            .to_ascii_lowercase()
    };
    let mut found: Vec<&PathBuf> = Vec::new();
    for script in scripts {
        let full = destination.join(script);
        if !full
            .metadata()
            .is_ok_and(|metadata| metadata.len() <= MAX_SCRIPT_BYTES)
        {
            continue;
        }
        let Ok(bytes) = fs::read(&full) else {
            continue;
        };
        let folder = script.parent().unwrap_or(Path::new(""));
        for named in script_programs(&String::from_utf8_lossy(&bytes)) {
            let wanted = key(&folder.join(&named));
            if let Some(exe) = executables.iter().find(|exe| key(exe) == wanted) {
                if !found.contains(&exe) {
                    found.push(exe);
                }
            }
        }
    }
    match found.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

/// The `.exe` paths a batch script names, relative to its own folder and with `/` between
/// folders: `"%~dp0bin\game.exe"` and `.\game.exe` are `bin/game.exe` and `game.exe`. Comments,
/// other variables and paths that leave the folder are skipped.
fn script_programs(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let line = line.trim_start().trim_start_matches('@');
        let lower = line.to_ascii_lowercase();
        if lower == "rem" || lower.starts_with("rem ") || lower.starts_with("::") {
            continue;
        }
        let mut from = 0;
        while let Some(at) = lower[from..].find(".exe") {
            let end = from + at + ".exe".len();
            from = end;
            // `.exe.config` or `.exes` is not a program's name.
            if lower[end..].starts_with(|c: char| c.is_ascii_alphanumeric() || c == '.' || c == '_')
            {
                continue;
            }
            let start = lower[..end]
                .rfind(|character: char| {
                    matches!(
                        character,
                        '"' | '\'' | ' ' | '\t' | '=' | '(' | '>' | '<' | '|' | '&'
                    )
                })
                .map_or(0, |at| at + 1);
            let mut path = lower[start..end].to_owned();
            for prefix in ["%~dp0", "%cd%"] {
                if let Some(rest) = path.strip_prefix(prefix) {
                    path = rest.to_owned();
                }
            }
            let path = path.replace('\\', "/");
            let mut path = path.as_str();
            loop {
                let rest = path.trim_start_matches('/');
                let rest = rest.strip_prefix("./").unwrap_or(rest);
                if rest == path {
                    break;
                }
                path = rest;
            }
            if path.is_empty()
                || path.contains(['%', ':'])
                || path.split('/').any(|part| part == "..")
            {
                continue;
            }
            found.push(path.to_owned());
        }
    }
    found
}

/// Last, when no program is named like the project: the one program whose name shares a word of
/// four letters or more with the project's (#350: scarlett-layer's `scarlett_studio.exe`, beside
/// its `loader.exe`). Tools are left out. None when no program does, or several do.
fn sharing_a_word(executables: &[PathBuf], names: &[&str]) -> Option<PathBuf> {
    let words: Vec<String> = names
        .iter()
        .flat_map(|name| {
            name_words(name)
                .into_iter()
                .take_while(|word| !ends_name(word))
        })
        .filter(|word| word.len() >= MIN_WORD_LEN)
        .collect();
    let matching: Vec<&PathBuf> = executables
        .iter()
        .filter(|path| !is_tool(path))
        .filter(|path| {
            name_words(&stem(path))
                .iter()
                .any(|word| words.contains(word))
        })
        .collect();
    match matching.as_slice() {
        [only] => Some((*only).clone()),
        _ => None,
    }
}

/// Whether a path is the victory program, named either way.
pub fn is_victory(executable: &Path) -> bool {
    executable
        .file_stem()
        .is_some_and(|name| name.eq_ignore_ascii_case("victory"))
}

/// Read only literal defaults from a companion script. The script itself is never run.
pub fn launch_defaults(directory: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut scripts: Vec<_> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
            (name.starts_with("play-") && name.ends_with(".cmd")).then_some(path)
        })
        .collect();
    scripts.sort();
    let [script] = scripts.as_slice() else {
        return Vec::new();
    };
    if !script
        .metadata()
        .is_ok_and(|metadata| metadata.len() <= MAX_SCRIPT_BYTES)
    {
        return Vec::new();
    }
    let Ok(contents) = fs::read_to_string(script) else {
        return Vec::new();
    };
    contents
        .lines()
        .filter_map(|line| {
            let (guard, assignment) = line
                .trim()
                .strip_prefix("if not defined ")?
                .split_once(" set \"")?;
            let (name, value) = assignment.strip_suffix('"')?.split_once('=')?;
            (guard == name
                && name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte)))
            .then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

/// The `VICTORY_*` settings a fork's own launch `.bat` sets at its top level, e.g.
/// `set "VICTORY_VSYNC=0"`. Indented lines (the bat's profile blocks inside `if`s) and
/// values that expand a `%variable%` are skipped. Read only; the script is never run.
pub fn batch_defaults(directory: &Path) -> Vec<(String, String)> {
    let Ok(entries) = fs::read_dir(directory) else {
        return Vec::new();
    };
    let mut found: Vec<Vec<(String, String)>> = entries
        .flatten()
        .filter(|entry| {
            entry
                .file_name()
                .to_string_lossy()
                .to_ascii_lowercase()
                .ends_with(".bat")
        })
        .filter(|entry| {
            entry
                .metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_SCRIPT_BYTES)
        })
        .filter_map(|entry| fs::read_to_string(entry.path()).ok())
        .map(|text| parse_batch_defaults(&text))
        .filter(|settings| !settings.is_empty())
        .collect();
    // Only a single launch script that sets settings is the project's; several are ambiguous.
    if found.len() == 1 {
        found.remove(0)
    } else {
        Vec::new()
    }
}

fn parse_batch_defaults(text: &str) -> Vec<(String, String)> {
    text.lines()
        .filter_map(|line| {
            let line = line.trim_end_matches('\r');
            let assignment = line.strip_prefix("set \"")?.strip_suffix('"')?;
            let (name, value) = assignment.split_once('=')?;
            (name.starts_with("VICTORY_")
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
                && !value.is_empty()
                && value
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte)))
            .then(|| (name.to_owned(), value.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    #[test]
    fn a_forks_top_level_victory_settings_are_read_and_its_profile_blocks_are_not() {
        // Indentation is written out: a `\` line continuation would strip it.
        let text = [
            "@echo off",
            "set \"VICTORY_LOG=info\"",
            "set \"VICTORY_FSR_PC=1\"",
            "set \"VICTORY_FRAMEGEN_AHEAD=1\"",
            "set \"VICTORY_FIDELITYFX_FRAMEGEN=%XEN_FRAMEGEN%\"",
            "set \"VICTORY_KBM_PC=1\"",
            "set \"VICTORY_SKIP_PIPELINES=240cb516c1af0bc3\"",
            "if /I \"%XEN_PROFILE%\"==\"safe\" (",
            "    set \"VICTORY_VSYNC=1\"",
            ")",
            "set \"FG_LABEL=ON\"",
        ]
        .join("\r\n");
        assert_eq!(
            parse_batch_defaults(&text),
            vec![
                ("VICTORY_LOG".to_string(), "info".to_string()),
                ("VICTORY_FSR_PC".to_string(), "1".to_string()),
                ("VICTORY_FRAMEGEN_AHEAD".to_string(), "1".to_string()),
                ("VICTORY_KBM_PC".to_string(), "1".to_string()),
                (
                    "VICTORY_SKIP_PIPELINES".to_string(),
                    "240cb516c1af0bc3".to_string()
                ),
            ]
        );
    }

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn a_release_with_tools_and_tests_beside_its_program_starts_the_one_named_like_it() {
        // OpenScarlett's release (issue #287): its front end, its command-line tool, samples,
        // a shader compiler and dozens of tests.
        let top = "OpenScarlett-v0.6.0-alpha-win64";
        let files: Vec<String> = [
            "dxc.exe",
            "gdk_3d_scene.exe",
            "openscarlett.exe",
            "OpenScarlettLauncher.exe",
            "ScarlettArena.exe",
            "SimpleTriangle_GDKX.exe",
            "test_launcher_updater.exe",
            "test_gdk_live.exe",
        ]
        .iter()
        .map(|file| format!("{top}/{file}"))
        .collect();
        let files: Vec<&str> = files.iter().map(String::as_str).collect();
        let names = [
            "OpenScarlett",
            "OpenScarlett",
            "OpenScarlett-v0.6.0-alpha-win64.zip",
        ];
        assert_eq!(
            main_program(&paths(&files), &names),
            Some(PathBuf::from(format!("{top}/OpenScarlettLauncher.exe")))
        );
        // Its download's name alone is enough (an imported ZIP).
        assert_eq!(
            main_program(&paths(&files), &[top]),
            Some(PathBuf::from(format!("{top}/OpenScarlettLauncher.exe")))
        );
        // Tools left out leave one program: that one, whatever its name.
        assert_eq!(
            main_program(
                &paths(&[
                    "Game.exe",
                    "unins000.exe",
                    "CrashReporter.exe",
                    "updater.exe"
                ]),
                &["Other"]
            ),
            Some(PathBuf::from("Game.exe"))
        );
        // The top folder's wins over a copy deeper down; the exact name over a longer one.
        assert_eq!(
            main_program(&paths(&["bin/Furr.exe", "Furr.exe"]), &["Furr"]),
            Some(PathBuf::from("Furr.exe"))
        );
        assert_eq!(
            main_program(&paths(&["FurrEditor.exe", "Furr.exe"]), &["Furr"]),
            Some(PathBuf::from("Furr.exe"))
        );
        // Several programs, none named like the project: no guess.
        assert_eq!(
            main_program(&paths(&["first.exe", "second.exe"]), &["Other"]),
            None
        );
        // Two front ends named like it are still two.
        assert_eq!(
            main_program(&paths(&["FooLauncher.exe", "Foo-gui.exe"]), &["Foo"]),
            None
        );
    }

    #[test]
    fn a_batch_scripts_programs_are_read_relative_to_its_folder() {
        let text = [
            r"@rem runs bin\old.exe",
            r":: tools\other.exe",
            "@echo off",
            r#"set "WSX_BOOTSTRAP=%~dp0bin\wsx_bootstrap.exe""#,
            r#"start "" "%WSX_BOOTSTRAP%" --sample"#,
            r".\Game.EXE -windowed",
            "copy game.exe.config backup",
            r"%~dp0..\outside.exe",
            r"%APPDATA%\x\elsewhere.exe",
            r"C:\Windows\notepad.exe",
        ]
        .join("\r\n");
        assert_eq!(
            script_programs(&text),
            ["bin/wsx_bootstrap.exe", "game.exe"]
        );
    }

    #[test]
    fn a_release_whose_programs_are_not_named_like_it_starts_the_one_its_script_or_name_says() {
        let root =
            std::env::temp_dir().join(format!("romevi-build-zip-named-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir(&root).unwrap();
        let options = zip::write::SimpleFileOptions::default();
        let zip = |name: &str, files: &[(&str, &[u8])]| {
            let archive = root.join(name);
            let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
            for (file, bytes) in files {
                writer.start_file(*file, options).unwrap();
                writer.write_all(bytes).unwrap();
            }
            writer.finish().unwrap();
            archive
        };
        // AnyXboxSeries v0.3.1 (#349, #351): two programs in bin\, and the start script the
        // README tells the player to double-click.
        let script: &[u8] = b"@echo off\r\nset \"WSX_BOOTSTRAP=%~dp0bin\\wsx_bootstrap.exe\"\r\nif not exist \"%WSX_BOOTSTRAP%\" exit /b 1\r\nstart \"\" \"%WSX_BOOTSTRAP%\" --sample\r\n";
        let any = zip(
            "any.zip",
            &[
                ("bin/d3d12_xs.dll", b"MZ"),
                ("bin/wsx_bootstrap.exe", b"MZ"),
                ("bin/wsx_graphics_probe.exe", b"MZ"),
                ("README.md", b"# AnyXboxSeries"),
                ("Start-SignalRun.cmd", script),
            ],
        );
        assert_eq!(
            extract(
                &any,
                &root.join("any"),
                &[
                    "anyxboxseries",
                    "AnyXboxSeries",
                    "AnyXboxSeries-v0.3.1-win-x64.zip"
                ]
            )
            .unwrap(),
            Extracted::Program(PathBuf::from("bin/wsx_bootstrap.exe"))
        );
        // Without the script nothing says which of the two to start.
        let bare = zip(
            "bare.zip",
            &[
                ("bin/wsx_bootstrap.exe", b"MZ"),
                ("bin/wsx_graphics_probe.exe", b"MZ"),
            ],
        );
        assert!(extract(&bare, &root.join("bare"), &["AnyXboxSeries"]).is_err());
        // scarlett-layer v0.69.0-pre (#350): its studio, its loader and its tests.
        let layer = zip(
            "layer.zip",
            &[
                ("loader.exe", b"MZ"),
                ("scarlett_studio.exe", b"MZ"),
                ("scarlett_hook.dll", b"MZ"),
                ("titles/scarlett_tests/scarlett_tests.exe", b"MZ"),
                ("README.txt", b"Launch scarlett_studio.exe"),
            ],
        );
        assert_eq!(
            extract(
                &layer,
                &root.join("layer"),
                &[
                    "scarlett-layer",
                    "scarlett-layer",
                    "scarlett-layer-v0.69.0-pre-win64.zip"
                ]
            )
            .unwrap(),
            Extracted::Program(PathBuf::from("scarlett_studio.exe"))
        );
        fs::remove_dir_all(root).unwrap();
        // Two programs sharing a word with the project's name are still two.
        assert_eq!(
            sharing_a_word(
                &paths(&["scarlett_studio.exe", "scarlett_viewer.exe"]),
                &["scarlett-layer"]
            ),
            None
        );
        // Short words (`any`) and a download's version and system words do not count.
        assert_eq!(
            sharing_a_word(&paths(&["any.exe", "win64.exe"]), &["Any-v1-win64.zip"]),
            None
        );
    }

    #[test]
    fn imports_nested_victory_with_support_files_and_rejects_traversal() {
        let root = std::env::temp_dir().join(format!("romevi-build-zip-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let archive = root.join("build.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer.start_file("cool_fox/victory.exe", options).unwrap();
        writer.write_all(b"fixture").unwrap();
        writer
            .start_file("cool_fox/Play-cool_fox.cmd", options)
            .unwrap();
        writer.write_all(b"if not defined VICTORY_RELAY set \"VICTORY_RELAY=2\"\n+if not defined VICTORY_DIR set \"VICTORY_DIR=%LOCALAPPDATA%\"\n").unwrap();
        writer.finish().unwrap();

        let destination = root.join("build");
        assert_eq!(
            extract(&archive, &destination, &[]).unwrap(),
            Extracted::Program(PathBuf::from("cool_fox/victory.exe"))
        );
        assert_eq!(
            launch_defaults(&destination.join("cool_fox")),
            [("VICTORY_RELAY".into(), "2".into())]
        );

        // A source tree whose scripts look like programs is imported for building.
        let source = root.join("source.zip");
        let mut writer = zip::ZipWriter::new(File::create(&source).unwrap());
        writer.start_file("tree-src/Cargo.toml", options).unwrap();
        writer.write_all(b"[workspace]\n").unwrap();
        writer
            .start_file("tree-src/.githooks/pre-commit", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer
            .start_file("tree-src/launcher/build.sh", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer.finish().unwrap();
        assert_eq!(
            extract(&source, &root.join("source"), &[]).unwrap(),
            Extracted::Source
        );

        // One script alone (a git hook) does not make a source tree a program.
        let hooked = root.join("hooked.zip");
        let mut writer = zip::ZipWriter::new(File::create(&hooked).unwrap());
        writer.start_file("neo-src/Cargo.toml", options).unwrap();
        writer.write_all(b"[workspace]\n").unwrap();
        writer
            .start_file("neo-src/.githooks/pre-commit", options)
            .unwrap();
        writer.write_all(b"#!/bin/sh\n").unwrap();
        writer.finish().unwrap();
        assert_eq!(
            extract(&hooked, &root.join("hooked"), &[]).unwrap(),
            Extracted::Source
        );

        // A release ZIP whose program has tests and a crash reporter beside it.
        let release = root.join("release.zip");
        let mut writer = zip::ZipWriter::new(File::create(&release).unwrap());
        for file in [
            "Cool-1.0/cool.exe",
            "Cool-1.0/test_cool.exe",
            "Cool-1.0/crashpad_handler.exe",
        ] {
            writer.start_file(file, options).unwrap();
            writer.write_all(b"MZ").unwrap();
        }
        writer.finish().unwrap();
        assert_eq!(
            extract(&release, &root.join("release"), &["Cool"]).unwrap(),
            Extracted::Program(PathBuf::from("Cool-1.0/cool.exe"))
        );

        let malicious = root.join("unsafe.zip");
        let mut writer = zip::ZipWriter::new(File::create(&malicious).unwrap());
        writer.start_file("../escape.exe", options).unwrap();
        writer.finish().unwrap();
        assert!(extract(&malicious, &root.join("unsafe"), &[]).is_err());
        assert!(!root.join("unsafe").exists());
        assert!(!root.join("escape.exe").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn entry_paths_accept_windows_slashes_and_refuse_leaving_the_folder() {
        assert_eq!(
            entry_parts(r"shims\AcpHal.dll"),
            Some(vec!["shims", "AcpHal.dll"])
        );
        assert_eq!(
            entry_parts(r"titles\dummy_title\"),
            Some(vec!["titles", "dummy_title"])
        );
        assert_eq!(entry_parts("./game/run.exe"), Some(vec!["game", "run.exe"]));
        assert_eq!(entry_parts("./"), Some(vec![]));
        for unsafe_path in [
            "../escape.exe",
            r"..\escape.exe",
            r"game\..\..\escape.exe",
            "/etc/passwd",
            r"\Windows\evil.dll",
            r"\\server\share\x.exe",
            "C:/Windows/evil.dll",
            r"C:\Windows\evil.dll",
            "C:evil.exe",
            "game/NUL.txt",
        ] {
            assert_eq!(entry_parts(unsafe_path), None, "{unsafe_path}");
        }
    }

    /// #380: scarlett-layer's release ZIP, made by Windows PowerShell, has `\` between folders.
    #[test]
    fn a_zip_with_windows_slashes_unpacks_into_its_folders() {
        let root =
            std::env::temp_dir().join(format!("romevi-build-zip-slashes-{}", std::process::id()));
        fs::create_dir_all(&root).unwrap();
        let archive = root.join("layer-win64.zip");
        let mut writer = zip::ZipWriter::new(File::create(&archive).unwrap());
        let options = zip::write::SimpleFileOptions::default();
        writer
            .add_directory(r"titles\dummy_title\", options)
            .unwrap();
        for (file, body) in [
            (r"shims\kernelx.dll", &b"MZ"[..]),
            ("hook.dll", b"MZ"),
            ("layer.exe", b"MZ"),
        ] {
            writer.start_file(file, options).unwrap();
            writer.write_all(body).unwrap();
        }
        writer.finish().unwrap();
        let destination = root.join("layer");
        assert_eq!(
            extract(&archive, &destination, &["layer"]).unwrap(),
            Extracted::Program(PathBuf::from("layer.exe"))
        );
        assert!(destination.join("shims").join("kernelx.dll").is_file());
        assert!(destination.join("titles").join("dummy_title").is_dir());

        let traversal = root.join("traversal.zip");
        let mut writer = zip::ZipWriter::new(File::create(&traversal).unwrap());
        writer.start_file(r"..\escape.exe", options).unwrap();
        writer.finish().unwrap();
        let error = extract(&traversal, &root.join("traversal"), &[]).unwrap_err();
        assert!(error.contains(r"..\escape.exe"), "{error}");
        assert!(!root.join("traversal").exists());
        fs::remove_dir_all(root).unwrap();
    }
}
