// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Options {
    pub ray_tracing: bool,
    pub probe_rays: bool,
    pub hooks: bool,
}

pub const RAY_TRACING: &[&str] = &["VICTORY_BVH_BUILDER"];
pub const PROBE_RAYS: &[&str] = &["VICTORY_ACTIVATE_RAYS", "VICTORY_RT_RESOLVE"];
pub const HOOKS: &[&str] = &["VICTORY_GPU_ONLY", "VICTORY_KNOWN_WRITES"];

/// The prefixes of the switches a build reads from its environment: `VICTORY_` for every
/// fork, `KLBF_` for KLBF Lab's own (its docs/klbf/LAUNCH-OPTIONS.md).
pub const SWITCH_PREFIXES: &[&str] = &["VICTORY_", "KLBF_"];

/// What KLBF Lab's own starters set so its `run` starts (`KLBF_LAUNCHER`). The launcher
/// never sets it or passes it on: that build starts only from its own launcher.
pub const OWN_STARTER_ONLY: &str = "KLBF_LAUNCHER";

/// Whether `name` is a switch the launcher passes to a build: a known prefix, then only
/// capitals, digits and `_`. Never [`OWN_STARTER_ONLY`].
pub fn is_switch_name(name: &str) -> bool {
    has_switch_prefix(name)
        && name != OWN_STARTER_ONLY
        && name
            .bytes()
            .all(|byte| byte.is_ascii_uppercase() || byte.is_ascii_digit() || byte == b'_')
}

/// Whether `name` starts with one of [`SWITCH_PREFIXES`] and has more after it.
pub fn has_switch_prefix(name: &str) -> bool {
    SWITCH_PREFIXES
        .iter()
        .any(|prefix| name.len() > prefix.len() && name.starts_with(prefix))
}

/// Read a literal launch hashtable and recognize the supported Scarlett flag mappings.
pub fn parse(script: &str) -> Result<(String, Options), String> {
    let lines: Vec<_> = script
        .trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .collect();
    let block = lines
        .iter()
        .enumerate()
        .find_map(|(index, line)| {
            let (variable, value) = line.split_once('=')?;
            let variable = variable.trim();
            if matches!(variable, "$set" | "$settings")
                && matches!(value.trim(), "@{" | "[ordered]@{")
            {
                Some((index + 1, variable))
            } else {
                None
            }
        })
        .ok_or(msg_str!(
            "Expected a $set or $settings PowerShell launch hashtable."
        ))?;
    let (start, variable) = block;
    let end = lines[start..]
        .iter()
        .position(|line| *line == "}")
        .ok_or(msg_str!("Could not find the end of the launch hashtable."))?
        + start;
    let defaults: BTreeMap<_, _> = lines[start..end]
        .iter()
        .flat_map(|line| assignments(line))
        .filter_map(|assignment| literal_assignment(assignment, None))
        .filter(|(key, _)| {
            !matches!(
                *key,
                "VICTORY_GAME_DIR" | "VICTORY_CACHE_DIR" | "VICTORY_DATA_DIR" | "VICTORY_CONFIG"
            )
        })
        .collect();
    if defaults.is_empty() {
        return Err(
            msg_str!("The script has no supported literal VICTORY_* launch defaults.").into(),
        );
    }
    let prefix = format!("{variable}.");
    let after = &lines[end + 1..];
    let options = Options {
        ray_tracing: has_flag(after, &prefix, &["if($raytracing)"], RAY_TRACING),
        probe_rays: has_flag(
            after,
            &prefix,
            &["if($proberays-and-not$raytracing)"],
            PROBE_RAYS,
        ),
        hooks: has_flag(
            after,
            &prefix,
            &["if($hooks-and-not$nohooks)", "if($hooks)"],
            HOOKS,
        ),
    };
    let switches = defaults
        .into_iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect::<Vec<_>>()
        .join("\n");
    Ok((switches, options))
}

/// The literal switches a launch script sets when it is run with no arguments: the main
/// hashtable, and the `if` / `elseif` / `else` branches its default path takes. A `[switch]`
/// parameter is off unless the `param` block gives it `= $true`; a condition the launcher cannot
/// read is taken as false. Later assignments win. Folder switches, values that are not plain
/// quoted text, and `$env:` lines are left out.
pub fn default_settings(script: &str) -> Vec<(String, String)> {
    #[derive(Clone, Copy)]
    struct Block {
        taken: bool,
        /// Whether this is a branch of an if chain, and whether a branch of the chain was taken.
        chain: Option<bool>,
    }
    let script = script.trim_start_matches('\u{feff}');
    let on_by_default = switches_on_by_default(script);
    let mut stack: Vec<Block> = Vec::new();
    // The if chain that just closed at this level: whether one of its branches was taken.
    let mut closed_chain: Option<bool> = None;
    let mut found: Vec<(String, String)> = Vec::new();
    let take = |text: &str, stack: &[Block], found: &mut Vec<(String, String)>| {
        if !stack.iter().all(|block| block.taken) {
            return;
        }
        for part in assignments(text) {
            let part = part.trim();
            // `$set.NAME = '1'` or `NAME = '1'` inside the hashtable; never `$env:NAME`.
            let part = match part.strip_prefix('$') {
                Some(rest) => match rest.split_once('.') {
                    Some((variable, rest))
                        if variable
                            .bytes()
                            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_') =>
                    {
                        rest
                    }
                    _ => continue,
                },
                None => part,
            };
            if let Some((key, value)) = literal_assignment(part, None) {
                if matches!(
                    key,
                    "VICTORY_GAME_DIR"
                        | "VICTORY_CACHE_DIR"
                        | "VICTORY_DATA_DIR"
                        | "VICTORY_CONFIG"
                ) {
                    continue;
                }
                found.retain(|(name, _)| name != key);
                found.push((key.to_owned(), value.to_owned()));
            }
        }
    };
    for line in script.lines() {
        let mut text = String::new();
        let mut quote = None;
        for character in line.chars() {
            match (quote, character) {
                (Some(open), character) => {
                    if open == character {
                        quote = None;
                    }
                    text.push(character);
                }
                (None, '\'' | '"') => {
                    quote = Some(character);
                    text.push(character);
                }
                (None, '#') => break,
                (None, '{') => {
                    let head = text
                        .split_whitespace()
                        .collect::<String>()
                        .to_ascii_lowercase();
                    let (taken, chain) = if let Some(condition) = head.strip_prefix("elseif") {
                        let earlier = closed_chain.unwrap_or(true);
                        let now = !earlier && condition_holds(condition, &on_by_default);
                        (now, Some(earlier || now))
                    } else if head == "else" {
                        let earlier = closed_chain.unwrap_or(true);
                        (!earlier, Some(true))
                    } else if let Some(condition) = head.strip_prefix("if") {
                        let now = condition_holds(condition, &on_by_default);
                        (now, Some(now))
                    } else {
                        // The hashtable (`$set = [ordered]@{`) is part of the default path; a
                        // loop, a script block or a function is not.
                        (head.ends_with("@"), None)
                    };
                    if head.ends_with('@') {
                        // What came before `@{` is the variable it is assigned to, not a switch.
                    } else {
                        take(&text, &stack, &mut found);
                    }
                    stack.push(Block { taken, chain });
                    closed_chain = None;
                    text.clear();
                }
                (None, '}') => {
                    take(&text, &stack, &mut found);
                    text.clear();
                    closed_chain = stack.pop().and_then(|block| block.chain);
                }
                (None, character) => {
                    if !character.is_whitespace() && closed_chain.is_some() {
                        // Something other than `else` after a closed chain ends it; `else`
                        // and `elseif` reach `{` with their head still in `text`.
                        let head = format!("{text}{character}");
                        let head = head.trim_start().to_ascii_lowercase();
                        if !"elseif".starts_with(head.as_str()) && !head.starts_with("elseif") {
                            closed_chain = None;
                        }
                    }
                    text.push(character);
                }
            }
        }
        take(&text, &stack, &mut found);
    }
    found
}

/// The `[switch]$Name = $true` parameters, in lower case.
fn switches_on_by_default(script: &str) -> Vec<String> {
    script
        .lines()
        .flat_map(|line| {
            let compact = line
                .split_whitespace()
                .collect::<String>()
                .to_ascii_lowercase();
            // Several parameters may share a line: `[switch]$A, [switch]$B = $true)`.
            compact
                .split("[switch]$")
                .skip(1)
                .filter_map(|rest| {
                    let (name, value) = rest.split_once('=')?;
                    let name_ok = name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_');
                    (name_ok && value.starts_with("$true")).then(|| name.to_owned())
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

/// Whether a condition, as `($name -and -not $other)` without spaces and in lower case, holds
/// with every switch at its default. Only switches joined by `-and` / `-or` (left to right, as
/// PowerShell reads them) and `-not` / `!` are read; anything else is false.
fn condition_holds(condition: &str, on_by_default: &[String]) -> bool {
    let Some(inner) = condition
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
    else {
        return false;
    };
    let term = |term: &str| -> Option<bool> {
        let (negated, name) = match term.strip_prefix("-not").or_else(|| term.strip_prefix('!')) {
            Some(rest) => (true, rest),
            None => (false, term),
        };
        let name = name.strip_prefix('$')?;
        if name.is_empty()
            || !name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        {
            return None;
        }
        Some(on_by_default.iter().any(|on| on == name) != negated)
    };
    let mut value = None;
    let mut rest = inner;
    let mut join: Option<&str> = None;
    loop {
        let next = [("-and", rest.find("-and")), ("-or", rest.find("-or"))]
            .into_iter()
            .filter_map(|(operator, at)| at.map(|at| (operator, at)))
            .min_by_key(|(_, at)| *at);
        let (piece, after) = match next {
            Some((operator, at)) => (&rest[..at], Some((operator, &rest[at + operator.len()..]))),
            None => (rest, None),
        };
        let Some(this) = term(piece) else {
            return false;
        };
        value = Some(match (value, join) {
            (None, _) => this,
            (Some(left), Some("-and")) => left && this,
            (Some(left), _) => left || this,
        });
        match after {
            Some((operator, tail)) => {
                join = Some(operator);
                rest = tail;
            }
            None => return value.unwrap_or(false),
        }
    }
}

fn assignments(line: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    let mut quote = None;
    let mut start = 0;
    for (index, character) in line.char_indices() {
        match (quote, character) {
            (Some(open), character) if open == character => quote = None,
            (None, '\'' | '"') => quote = Some(character),
            (None, ';') => {
                parts.push(&line[start..index]);
                start = index + 1;
            }
            (None, '#') => {
                parts.push(&line[start..index]);
                return parts;
            }
            _ => {}
        }
    }
    parts.push(&line[start..]);
    parts
}

fn literal_assignment<'a>(assignment: &'a str, prefix: Option<&str>) -> Option<(&'a str, &'a str)> {
    let (key, value) = assignment.trim().split_once('=')?;
    let key = key.trim();
    let key = prefix.map_or(Some(key), |prefix| key.strip_prefix(prefix))?;
    if !is_switch_name(key) {
        return None;
    }
    let value = value.trim();
    let quote = value.chars().next()?;
    if !matches!(quote, '\'' | '"') {
        return None;
    }
    let (literal, tail) = value[1..].split_once(quote)?;
    let tail = tail.trim();
    if (!tail.is_empty() && !tail.starts_with('#'))
        || literal
            .chars()
            .any(|character| character.is_control() || matches!(character, '$' | '`'))
    {
        return None;
    }
    Some((key, literal))
}

fn has_flag(lines: &[&str], prefix: &str, guards: &[&str], keys: &[&str]) -> bool {
    lines.iter().enumerate().any(|(index, line)| {
        let Some((guard, first)) = line.split_once('{') else {
            return false;
        };
        let guard = guard
            .split_whitespace()
            .collect::<String>()
            .to_ascii_lowercase();
        if !guards.contains(&guard.as_str()) {
            return false;
        }
        let mut values = BTreeMap::new();
        for part in std::iter::once(first).chain(lines[index + 1..].iter().copied()) {
            let (content, end) = part
                .split_once('}')
                .map_or((part, false), |(before, _)| (before, true));
            if !content.trim_start().starts_with('#') {
                values.extend(
                    assignments(content)
                        .into_iter()
                        .filter_map(|value| literal_assignment(value, Some(prefix))),
                );
            }
            if end {
                return keys.iter().all(|key| values.get(key) == Some(&"1"));
            }
        }
        false
    })
}

pub fn enabled(switches: &str, keys: &[&str]) -> bool {
    keys.iter().all(|key| {
        switches
            .lines()
            .rev()
            .filter_map(|line| line.split_once('='))
            .find(|(name, _)| name.trim() == *key)
            .is_some_and(|(_, value)| value.trim() == "1")
    })
}

pub fn set_enabled(switches: &mut String, keys: &[&str], enabled: bool) {
    let mut lines: Vec<_> = switches
        .lines()
        .filter(|line| {
            !line
                .split_once('=')
                .is_some_and(|(key, _)| keys.contains(&key.trim()))
        })
        .map(str::to_owned)
        .collect();
    lines.extend(
        keys.iter()
            .map(|key| format!("{key}={}", u8::from(enabled))),
    );
    *switches = lines.join("\n");
}

#[cfg(test)]
#[test]
fn reads_scarlett_style_defaults_and_recognizes_supported_flags() {
    let script = r#"
$set = [ordered]@{
    VICTORY_GAME_DIR = $Game
    VICTORY_CACHE_DIR = 'C:/Author/cache'
    VICTORY_JOIN_COPIES = '1'; VICTORY_CARD_AWAKE = '0'
    VICTORY_VALUE = 'a;b#c' # comment; VICTORY_IGNORED = '1'
    VICTORY_DYNAMIC = "$value"
}
if ($Hooks -and -not $NoHooks) {
    $set.VICTORY_GPU_ONLY = '1'; $set.VICTORY_KNOWN_WRITES = '1'
}
if ($ProbeRays -and -not $RayTracing) { $set.VICTORY_ACTIVATE_RAYS = '1'; $set.VICTORY_RT_RESOLVE = '1' }
if ($RayTracing) { $set.VICTORY_BVH_BUILDER = '1' }
if ($AutoStart) { $set.VICTORY_AUTO_INPUT = '1' }
"#;
    let (mut switches, options) = parse(script).unwrap();
    assert_eq!(
        options,
        Options {
            ray_tracing: true,
            probe_rays: true,
            hooks: true
        }
    );
    assert_eq!(
        switches,
        "VICTORY_CARD_AWAKE=0\nVICTORY_JOIN_COPIES=1\nVICTORY_VALUE=a;b#c"
    );
    set_enabled(&mut switches, PROBE_RAYS, true);
    assert!(enabled(&switches, PROBE_RAYS));
    set_enabled(&mut switches, PROBE_RAYS, false);
    assert!(!enabled(&switches, PROBE_RAYS));
    assert_eq!(switches.matches("VICTORY_RT_RESOLVE=").count(), 1);
    assert_eq!(
        parse("$settings = @{\nVICTORY_LOG = 'warn'\n}").unwrap().1,
        Options::default()
    );
    assert!(parse("Write-Host 'No launch hashtable'").is_err());
}

#[cfg(test)]
#[test]
fn reads_klbf_switches_but_never_the_own_starter_mark() {
    // KLBF Lab's play.ps1: its own switches next to VICTORY_ ones, and the mark its `run` checks.
    let script = r#"
$set = [ordered]@{
    VICTORY_GAME_DIR  = $Game
    KLBF_LAUNCHER     = 'play.ps1'
    VICTORY_PIPELINE_BOOK = '1'
    KLBF_ALLOCATOR_TRIM = '1'; KLBF_SLOT_EVICT = '1'; KLBF_BUDGET_PACK = '1'
    KLBF_lower = '1'
}
"#;
    let (switches, _) = parse(script).unwrap();
    assert_eq!(
        switches,
        "KLBF_ALLOCATOR_TRIM=1\nKLBF_BUDGET_PACK=1\nKLBF_SLOT_EVICT=1\nVICTORY_PIPELINE_BOOK=1"
    );
    assert!(is_switch_name("KLBF_FPS_CAP"));
    assert!(is_switch_name("VICTORY_LOG"));
    assert!(!is_switch_name(OWN_STARTER_ONLY));
    assert!(!is_switch_name("KLBF_"));
    assert!(!is_switch_name("PATH"));
    assert!(!is_switch_name("KLBF_FPS CAP"));
}

#[cfg(test)]
#[test]
fn default_settings_follow_the_scripts_default_path_only() {
    // KLBF Lab's scripts/play.ps1: -Safe off, so its else branch is the default.
    let simple = r#"
param([switch]$Safe, [switch]$RayTracing, [hashtable]$More = @{})
$settings = @{
    VICTORY_RELAY = '2'; VICTORY_CARD_AWAKE = '1'
    VICTORY_GAME_DIR = $Game
}
if ($Safe) {
    $settings.VICTORY_UNDER_WIDE = '0'; $settings.VICTORY_LAND_ECHO = '0'
} else {
    $settings.VICTORY_THIN = '1'; $settings.VICTORY_JOIN_PARTS = '8'
}
if ($RayTracing) { $settings.VICTORY_BVH_BUILDER = '1' }
foreach ($k in $More.Keys) { $settings[$k] = $More[$k] }
Get-ChildItem Env:VICTORY_* | Where-Object { $_.Name -notin $paths } | ForEach-Object { Remove-Item "Env:$($_.Name)" }
$env:KLBF_LAUNCHER = 'scripts/play.ps1'
$env:VICTORY_LOG = 'trace'
"#;
    let found = default_settings(simple);
    let names: Vec<_> = found
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    assert_eq!(
        names,
        [
            "VICTORY_RELAY=2",
            "VICTORY_CARD_AWAKE=1",
            "VICTORY_THIN=1",
            "VICTORY_JOIN_PARTS=8"
        ]
    );
    // play-scarlett.ps1's guards: `-not` of an off switch is on; a later value wins.
    let guarded = r#"
param([switch]$Hooks, [switch]$NoHooks, [switch]$NoProbeRays, [switch]$RayTracing, [switch]$Fast = $true)
$set = [ordered]@{
    VICTORY_PIPELINE_WAIT_MS = '500'
}
if ($Hooks -and -not $NoHooks) {
    $set.VICTORY_GPU_ONLY = '1'
}
if (-not $NoProbeRays -and -not $RayTracing) { $set.VICTORY_PROBE_RAYS = '1' }
if ($Fast) { $set.VICTORY_PIPELINE_WAIT_MS = '24' }
if ($RayTracing) { $set.VICTORY_A = '1' } elseif (-not $Hooks) { $set.VICTORY_B = '1' } else { $set.VICTORY_C = '1' }
if ($Build -eq 'release') { $set.VICTORY_D = '1' }
"#;
    let found = default_settings(guarded);
    let names: Vec<_> = found
        .iter()
        .map(|(key, value)| format!("{key}={value}"))
        .collect();
    assert_eq!(
        names,
        [
            "VICTORY_PROBE_RAYS=1",
            "VICTORY_PIPELINE_WAIT_MS=24",
            "VICTORY_B=1"
        ]
    );
}
