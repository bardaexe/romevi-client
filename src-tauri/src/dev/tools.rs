// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! Settings › Developer › Tools: what the launcher recommends, and what is optional, for people
//! who build, test and debug projects. Git, Rust and the C++ build tools are not here: every
//! player needs them, and Settings › Game and tools installs them (tools.rs).
//!
//! Each tool installs with the system's own installer when the developer presses Install:
//! winget on Windows, Homebrew on macOS, npm (from Node.js) for the command-line agents
//! everywhere. Anything else opens the tool's own page. An install runs on its own thread; its
//! state is shown in the section until the launcher restarts.

use crate::core::notify::Ctx;
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::Mutex;

/// How many of a failed install's last output lines its error shows.
const FAILURE_LINES: usize = 4;

#[derive(Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum Tier {
    Recommended,
    Optional,
}

/// How a tool is installed on one system.
#[derive(Clone, Copy)]
enum Via {
    Winget(&'static str),
    /// A Homebrew formula, or a cask with `cask: true`.
    Brew {
        name: &'static str,
        cask: bool,
    },
    /// A global npm package (needs Node.js).
    Npm(&'static str),
    /// Only the tool's page: the player installs it themselves.
    Page,
}

pub(crate) struct DevTool {
    /// The id the window's text is under (`settings.developer.tools.<id>`).
    pub id: &'static str,
    /// The product's own name (not translated).
    pub name: &'static str,
    pub tier: Tier,
    /// Commands that show the tool is there (any one).
    detect: &'static [&'static str],
    windows: Via,
    macos: Via,
    linux: Via,
    pub page: &'static str,
}

const fn brew(name: &'static str) -> Via {
    Via::Brew { name, cask: false }
}
const fn cask(name: &'static str) -> Via {
    Via::Brew { name, cask: true }
}

pub(crate) const TOOLS: &[DevTool] = &[
    DevTool {
        id: "node",
        name: "Node.js",
        tier: Tier::Recommended,
        detect: &["node"],
        windows: Via::Winget("OpenJS.NodeJS.LTS"),
        macos: brew("node"),
        linux: Via::Page,
        page: "https://nodejs.org/en/download",
    },
    DevTool {
        id: "python",
        name: "Python",
        tier: Tier::Recommended,
        detect: &["python3", "python"],
        windows: Via::Winget("Python.Python.3.12"),
        macos: brew("python"),
        linux: Via::Page,
        page: "https://www.python.org/downloads/",
    },
    DevTool {
        id: "cmake",
        name: "CMake",
        tier: Tier::Recommended,
        detect: &["cmake"],
        windows: Via::Winget("Kitware.CMake"),
        macos: brew("cmake"),
        linux: Via::Page,
        page: "https://cmake.org/download/",
    },
    DevTool {
        id: "ninja",
        name: "Ninja",
        tier: Tier::Recommended,
        detect: &["ninja"],
        windows: Via::Winget("Ninja-build.Ninja"),
        macos: brew("ninja"),
        linux: Via::Page,
        page: "https://ninja-build.org",
    },
    DevTool {
        id: "llvm",
        name: "LLVM (clang, lld)",
        tier: Tier::Recommended,
        detect: &["clang"],
        windows: Via::Winget("LLVM.LLVM"),
        macos: brew("llvm"),
        linux: Via::Page,
        page: "https://releases.llvm.org",
    },
    DevTool {
        id: "sccache",
        name: "sccache",
        tier: Tier::Recommended,
        detect: &["sccache"],
        windows: Via::Winget("Mozilla.sccache"),
        macos: brew("sccache"),
        linux: Via::Page,
        page: "https://github.com/mozilla/sccache",
    },
    DevTool {
        id: "gh",
        name: "GitHub CLI",
        tier: Tier::Recommended,
        detect: &["gh"],
        windows: Via::Winget("GitHub.cli"),
        macos: brew("gh"),
        linux: Via::Page,
        page: "https://cli.github.com",
    },
    DevTool {
        id: "vscode",
        name: "Visual Studio Code",
        tier: Tier::Recommended,
        detect: &["code"],
        windows: Via::Winget("Microsoft.VisualStudioCode"),
        macos: cask("visual-studio-code"),
        linux: Via::Page,
        page: "https://code.visualstudio.com",
    },
    DevTool {
        id: "claude",
        name: "Claude Code",
        tier: Tier::Optional,
        detect: &["claude"],
        windows: Via::Npm("@anthropic-ai/claude-code"),
        macos: Via::Npm("@anthropic-ai/claude-code"),
        linux: Via::Npm("@anthropic-ai/claude-code"),
        page: "https://docs.claude.com/en/docs/claude-code/overview",
    },
    DevTool {
        id: "codex",
        name: "Codex CLI",
        tier: Tier::Optional,
        detect: &["codex"],
        windows: Via::Npm("@openai/codex"),
        macos: Via::Npm("@openai/codex"),
        linux: Via::Npm("@openai/codex"),
        page: "https://github.com/openai/codex",
    },
    DevTool {
        id: "gemini",
        name: "Gemini CLI",
        tier: Tier::Optional,
        detect: &["gemini"],
        windows: Via::Npm("@google/gemini-cli"),
        macos: Via::Npm("@google/gemini-cli"),
        linux: Via::Npm("@google/gemini-cli"),
        page: "https://github.com/google-gemini/gemini-cli",
    },
    DevTool {
        id: "rea",
        name: "REA",
        tier: Tier::Optional,
        detect: &["rea"],
        windows: Via::Npm("rea-agents"),
        macos: Via::Npm("rea-agents"),
        linux: Via::Npm("rea-agents"),
        page: "https://github.com/morluto/rea",
    },
    DevTool {
        id: "ghidra",
        name: "Ghidra",
        tier: Tier::Optional,
        detect: &["ghidraRun"],
        windows: Via::Page,
        macos: cask("ghidra"),
        linux: Via::Page,
        page: "https://ghidra-sre.org",
    },
    DevTool {
        id: "renderdoc",
        name: "RenderDoc",
        tier: Tier::Optional,
        detect: &["renderdoccmd", "qrenderdoc"],
        windows: Via::Winget("BaldurKarlsson.RenderDoc"),
        macos: Via::Page,
        linux: Via::Page,
        page: "https://renderdoc.org",
    },
    DevTool {
        id: "windbg",
        name: "WinDbg",
        tier: Tier::Optional,
        detect: &["windbgx", "cdb"],
        windows: Via::Winget("Microsoft.WinDbg"),
        macos: Via::Page,
        linux: Via::Page,
        page: "https://aka.ms/windbg/download",
    },
    DevTool {
        id: "procdump",
        name: "ProcDump",
        tier: Tier::Optional,
        detect: &["procdump", "procdump64"],
        windows: Via::Winget("Microsoft.Sysinternals.ProcDump"),
        macos: Via::Page,
        linux: Via::Page,
        page: "https://learn.microsoft.com/sysinternals/downloads/procdump",
    },
];

impl DevTool {
    fn via(&self) -> Via {
        if cfg!(windows) {
            self.windows
        } else if cfg!(target_os = "macos") {
            self.macos
        } else {
            self.linux
        }
    }

    /// A tool that only makes sense on Windows (a debugger for Windows programs) is not offered elsewhere.
    fn offered(&self) -> bool {
        cfg!(windows) || !matches!(self.id, "windbg" | "procdump")
    }
}

/// Where an install is.
#[derive(Clone, Serialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub(crate) enum Install {
    Running,
    /// Installed. A program put on the PATH by its installer may need a new terminal (or a
    /// launcher restart) to be found.
    Done,
    Failed {
        error: String,
    },
}

static INSTALLS: Mutex<BTreeMap<&'static str, Install>> = Mutex::new(BTreeMap::new());

#[derive(Serialize)]
pub(crate) struct DevToolView {
    id: &'static str,
    name: &'static str,
    tier: Tier,
    found: bool,
    /// Install can run here (else only the page opens).
    installable: bool,
    page: &'static str,
    install: Option<Install>,
}

/// Every tool offered on this system, with whether it is there.
pub(crate) fn view() -> Vec<DevToolView> {
    let found = crate::dev::kit::found_any(TOOLS.iter().flat_map(|t| t.detect.iter().copied()));
    let installs = INSTALLS.lock().unwrap().clone();
    TOOLS
        .iter()
        .filter(|t| t.offered())
        .map(|tool| DevToolView {
            id: tool.id,
            name: tool.name,
            tier: tool.tier,
            found: tool.detect.iter().any(|d| found.iter().any(|f| f == d)),
            installable: !matches!(tool.via(), Via::Page),
            page: tool.page,
            install: installs.get(tool.id).cloned(),
        })
        .collect()
}

/// The tool's page, for the "Open page" button. Only the catalog's own https links.
pub(crate) fn page(id: &str) -> Option<&'static str> {
    TOOLS.iter().find(|t| t.id == id).map(|t| t.page)
}

/// Starts installing `id` on its own thread. Errors only for an unknown tool, one that is
/// installing already, or one with no installer here.
pub(crate) fn start_install(id: &str, ctx: &Ctx) -> Result<(), String> {
    let tool = TOOLS
        .iter()
        .find(|t| t.id == id && t.offered())
        .ok_or_else(|| format!("Unknown tool: {id}"))?;
    let via = tool.via();
    if matches!(via, Via::Page) {
        return Err(format!(
            "{} is installed from its own page: {}",
            tool.name, tool.page
        ));
    }
    {
        let mut installs = INSTALLS.lock().unwrap();
        if matches!(installs.get(tool.id), Some(Install::Running)) {
            return Ok(());
        }
        installs.insert(tool.id, Install::Running);
    }
    ctx.request_repaint();
    let ctx = ctx.clone();
    let id = tool.id;
    std::thread::spawn(move || {
        let result = install(via);
        let state = match result {
            Ok(()) => Install::Done,
            Err(error) => Install::Failed { error },
        };
        INSTALLS.lock().unwrap().insert(id, state);
        crate::dev::kit::forget_found();
        ctx.request_repaint();
    });
    Ok(())
}

fn install(via: Via) -> Result<(), String> {
    let mut command = match via {
        Via::Winget(id) => {
            let mut command = Command::new("winget");
            command.args([
                "install",
                "--id",
                id,
                "--exact",
                "--source",
                "winget",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
            ]);
            command
        }
        Via::Brew { name, cask } => {
            let brew = ["/opt/homebrew/bin/brew", "/usr/local/bin/brew"]
                .into_iter()
                .find(|p| Path::new(p).is_file())
                .ok_or("Homebrew is not installed: see https://brew.sh")?;
            let mut command = Command::new(brew);
            command.arg("install");
            if cask {
                command.arg("--cask");
            }
            command.arg(name);
            command
        }
        Via::Npm(package) => npm(&["install", "--global", package])?,
        Via::Page => return Err("no installer".into()),
    };
    command.stdin(Stdio::null());
    crate::platform::hide_window(&mut command);
    let output = command.output().map_err(|e| e.to_string())?;
    if output.status.success() {
        return Ok(());
    }
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    // winget's "already installed, no newer version".
    if matches!(via, Via::Winget(_)) && crate::build::tools::winget_already_installed(&text) {
        return Ok(());
    }
    let last: Vec<&str> = text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .rev()
        .take(FAILURE_LINES)
        .collect();
    let detail: Vec<&str> = last.into_iter().rev().collect();
    Err(crate::fix::report::scrub(
        &format!(
            "exit {}: {}",
            output.status.code().unwrap_or(-1),
            detail.join(" | ")
        ),
        &[],
    ))
}

/// npm with fixed arguments. On Windows npm is a `.cmd` file, which only `cmd /C` starts.
fn npm(args: &[&str]) -> Result<Command, String> {
    if !crate::dev::kit::found_any(["npm"])
        .iter()
        .any(|f| f == "npm")
    {
        return Err("npm was not found: install Node.js first (Recommended tools).".into());
    }
    let mut command = if cfg!(windows) {
        let mut command = Command::new("cmd");
        command.args(["/D", "/C", "npm"]);
        command
    } else {
        Command::new("npm")
    };
    command.args(args);
    Ok(command)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_are_unique_and_pages_are_https() {
        let mut ids: Vec<&str> = TOOLS.iter().map(|t| t.id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), TOOLS.len());
        assert!(TOOLS.iter().all(|t| t.page.starts_with("https://")));
        assert!(TOOLS.iter().all(|t| !t.detect.is_empty()));
    }
}
