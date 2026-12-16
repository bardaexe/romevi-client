// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Developer mode's agent kit (Settings › Developer). The agent tool, its MCP server, the
//! developer guide and the Claude Code skill (`skill/romevi/`) are built into the launcher
//! and written to `<workspace>/agent/`, so the workflow works from an installed launcher too,
//! not only from a source checkout. `kit.json` beside them names this launcher's program, which
//! the tool's `fix` runs with `--fix`. Install skill copies the skill to Claude Code's folder.
//! Also: which programs are on the PATH, for the Developer section's tools (dev_tools.rs).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long the programs found on the PATH are taken from the cache.
const FOUND_CACHE: Duration = Duration::from_secs(15);

const AGENT: &str = include_str!("../../../scripts/romevi-agent.mjs");
const MCP: &str = include_str!("../../../scripts/romevi-mcp.mjs");
const GUIDE: &str = include_str!("../../../docs/DEVELOPER.md");

/// The Claude Code skill (`skills/romevi/`), by each file's path inside its folder.
const SKILL: [(&str, &str); 10] = [
    ("SKILL.md", include_str!("../../../skills/romevi/SKILL.md")),
    (
        "references/cli.md",
        include_str!("../../../skills/romevi/references/cli.md"),
    ),
    (
        "references/agent-tool.md",
        include_str!("../../../skills/romevi/references/agent-tool.md"),
    ),
    (
        "references/mcp.md",
        include_str!("../../../skills/romevi/references/mcp.md"),
    ),
    (
        "references/workflows.md",
        include_str!("../../../skills/romevi/references/workflows.md"),
    ),
    (
        "references/platforms.md",
        include_str!("../../../skills/romevi/references/platforms.md"),
    ),
    (
        "references/projects.md",
        include_str!("../../../skills/romevi/references/projects.md"),
    ),
    (
        "references/launcher-internals.md",
        include_str!("../../../skills/romevi/references/launcher-internals.md"),
    ),
    (
        "references/agent-runner.md",
        include_str!("../../../skills/romevi/references/agent-runner.md"),
    ),
    (
        "references/harness.md",
        include_str!("../../../skills/romevi/references/harness.md"),
    ),
];

/// Where the kit keeps the skill.
const SKILL_DIR: &str = "skill/romevi";

/// The kit's folder.
pub(crate) fn folder(workspace: &Path) -> PathBuf {
    workspace.join("agent")
}

/// Writes the kit (only the files that changed) and returns its folder.
pub(crate) fn write(workspace: &Path) -> Result<PathBuf, String> {
    let dir = folder(workspace);
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let exe = std::env::current_exe()
        .map(|p| p.display().to_string())
        .unwrap_or_default();
    let kit = serde_json::json!({
        "launcher": exe,
        "version": env!("CARGO_PKG_VERSION"),
    });
    let mut files: Vec<(String, String)> = vec![
        ("romevi-agent.mjs".into(), AGENT.to_string()),
        ("romevi-mcp.mjs".into(), MCP.to_string()),
        ("DEVELOPER.md".into(), GUIDE.to_string()),
        (
            "kit.json".into(),
            serde_json::to_string_pretty(&kit).unwrap_or_default(),
        ),
    ];
    // `romevi` (`romevi.cmd` on Windows): the launcher's CLI from a terminal (cli.rs).
    if let Ok(exe) = std::env::current_exe() {
        files.extend(
            crate::cli::shims(&exe)
                .into_iter()
                .map(|(name, text)| (name.to_string(), text)),
        );
    }
    files.extend(
        SKILL
            .iter()
            .map(|(name, text)| (format!("{SKILL_DIR}/{name}"), text.to_string())),
    );
    for (name, text) in files {
        let path = dir.join(&name);
        if std::fs::read_to_string(&path).is_ok_and(|old| old == text) {
            continue;
        }
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        if name == "romevi" {
            crate::platform::make_executable(&path);
        }
    }
    Ok(dir)
}

/// Claude Code's folder for this skill, `~/.claude/skills/romevi` on every system: the
/// home folder is `%USERPROFILE%` on Windows, `$HOME` elsewhere.
fn claude_skill_dir() -> Result<PathBuf, String> {
    let names: &[&str] = if cfg!(windows) {
        &["USERPROFILE", "HOME"]
    } else {
        &["HOME"]
    };
    let home = names
        .iter()
        .filter_map(std::env::var_os)
        .find(|h| !h.is_empty())
        .ok_or("HOME is not set.")?;
    Ok(Path::new(&home)
        .join(".claude")
        .join("skills")
        .join("romevi"))
}

/// Claude Code has this skill (Install skill ran, or the player put it there).
pub(crate) fn skill_installed() -> bool {
    claude_skill_dir().is_ok_and(|dir| dir.join("SKILL.md").is_file())
}

/// The skill's SKILL.md, for agents that cannot load the skill itself (agent_runner.rs).
pub(crate) fn skill_text() -> &'static str {
    SKILL[0].1
}

/// Settings › Developer › Install skill: writes the kit, then copies its skill folder to
/// Claude Code's skills folder. Replaces only that one folder. Returns where it went.
pub(crate) fn install_skill(workspace: &Path) -> Result<PathBuf, String> {
    let kit = write(workspace)?;
    let to = claude_skill_dir()?;
    copy_skill(&kit.join(SKILL_DIR), &to)?;
    Ok(to)
}

/// Copies the skill's files from `from` to `to`, after removing what was in `to` (an older
/// copy of the same skill), so files the skill no longer has do not stay behind.
fn copy_skill(from: &Path, to: &Path) -> Result<(), String> {
    if to.exists() {
        std::fs::remove_dir_all(to).map_err(|e| format!("{}: {e}", to.display()))?;
    }
    for (name, _) in SKILL {
        let target = to.join(name);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
        }
        std::fs::copy(from.join(name), &target)
            .map_err(|e| format!("{}: {e}", target.display()))?;
    }
    Ok(())
}

/// The kit is written once per run while Developer mode is on: the first snapshot after it
/// turns on writes it, later ones only return the folder.
pub(crate) fn ensure(workspace: &Path) -> Option<PathBuf> {
    static WRITTEN: Mutex<Option<PathBuf>> = Mutex::new(None);
    let mut written = WRITTEN.lock().unwrap();
    let dir = folder(workspace);
    if written.as_deref() != Some(dir.as_path()) {
        *written = Some(write(workspace).ok()?);
    }
    written.clone()
}

/// Programs on the PATH, by name, looked at again at most every 15 seconds.
static FOUND: Mutex<Option<(Instant, BTreeMap<String, bool>)>> = Mutex::new(None);

/// Which of `names` are on the PATH (cached for 15 seconds).
pub(crate) fn found_any<'a>(names: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    let mut cache = FOUND.lock().unwrap();
    if cache
        .as_ref()
        .is_none_or(|(at, _)| at.elapsed() >= FOUND_CACHE)
    {
        *cache = Some((Instant::now(), BTreeMap::new()));
    }
    let (_, known) = cache.as_mut().unwrap();
    names
        .into_iter()
        .filter(|name| {
            *known
                .entry(name.to_string())
                .or_insert_with(|| on_path(name))
        })
        .map(str::to_string)
        .collect()
}

/// Looks at the PATH again at the next question (after an install).
pub(crate) fn forget_found() {
    *FOUND.lock().unwrap() = None;
}

/// `name` is a program on the PATH (with the system's program extensions on Windows).
fn on_path(name: &str) -> bool {
    let Some(path) = std::env::var_os("PATH") else {
        return false;
    };
    let extensions: Vec<String> = if cfg!(windows) {
        std::env::var("PATHEXT")
            .unwrap_or_else(|_| ".EXE;.CMD;.BAT".into())
            .split(';')
            .filter(|e| !e.is_empty())
            .map(|e| e.to_ascii_lowercase())
            .collect()
    } else {
        vec![String::new()]
    };
    std::env::split_paths(&path).any(|dir| {
        extensions
            .iter()
            .any(|ext| dir.join(format!("{name}{ext}")).is_file())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_kit_is_written_with_the_launcher_named() {
        let dir = std::env::temp_dir().join(format!("vil-dev-kit-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let kit = write(&dir).unwrap();
        for name in [
            "romevi-agent.mjs",
            "romevi-mcp.mjs",
            "DEVELOPER.md",
            "kit.json",
            "skill/romevi/SKILL.md",
            "skill/romevi/references/cli.md",
            "skill/romevi/references/launcher-internals.md",
        ] {
            assert!(kit.join(name).is_file(), "{name}");
        }
        let json: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(kit.join("kit.json")).unwrap()).unwrap();
        assert!(json["launcher"].is_string());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_skill_names_itself_and_its_references() {
        let (_, skill) = SKILL[0];
        let skill = skill.replace("\r\n", "\n");
        assert!(skill.starts_with("---\nname: romevi\ndescription: "));
        for (name, _) in SKILL.iter().skip(1) {
            assert!(skill.contains(name), "SKILL.md points at {name}");
        }
    }

    #[test]
    fn installing_the_skill_replaces_an_old_copy() {
        let dir = std::env::temp_dir().join(format!("vil-dev-skill-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let kit = write(&dir.join("ws")).unwrap();
        let to = dir.join(".claude").join("skills").join("romevi");
        std::fs::create_dir_all(&to).unwrap();
        std::fs::write(to.join("stale.md"), "old").unwrap();
        copy_skill(&kit.join(SKILL_DIR), &to).unwrap();
        assert!(!to.join("stale.md").exists());
        for (name, text) in SKILL {
            assert_eq!(std::fs::read_to_string(to.join(name)).unwrap(), text);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
