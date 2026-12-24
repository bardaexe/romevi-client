// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! A start of a game another launcher started, with ROME VI in it as a mod
//! ([`crate::online::attached`]): the same program with the arguments, the folder and the variables
//! the player's launcher gave it.
//!
//! Into a server three things differ: ROME VI is told the server, the saves are in a folder of ROME
//! VI's own, and where the runtime can be told so, ROME VI is the only mod it loads. No file of the
//! runtime, of another mod or of the player's saves is changed. Back to single player nothing
//! differs but the link to this launcher.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::online::attached::{Game, OWN_MOD};
use crate::online::join::GameLink;
use crate::play::game_start::told_of_server;
use crate::play::OnlineServer;

/// How ROME VI's own variables start. Another run's are not kept, but for its home's.
const OURS: &str = "ROMEVI_";
/// The folders in ROME VI's home: the framework's own, the saves of servers in it, and the mods
/// folder that holds ROME VI alone.
const FRAMEWORK_HOME: &str = "data";
const SAVES: &str = "saves";
const ONLY_OURS: &str = "only";
/// The saves' folder of a server that names no world.
const NO_WORLD: &str = "server";
/// What turns a switch of a runtime on.
const ON: &str = "1";

/// Where the framework keeps its own files, streamed assets among them, in ROME VI's `home`.
pub(crate) fn framework_home(home: &Path) -> PathBuf {
    home.join(FRAMEWORK_HOME)
}

/// The start of `game` into `server`, with everything it needs made in ROME VI's `home`.
pub(crate) fn into_server(
    game: &Game,
    home: &Path,
    server: &OnlineServer,
    link: &GameLink,
    strict_handles: bool,
) -> Result<Command, String> {
    let data_variable = game.switches.data_folder.as_deref().ok_or(msg_str!(
        "This game runtime cannot keep your story's saves apart, so ROME VI does not go online with it."
    ))?;
    let failed = |error| msg!("Could not prepare the game for the server: {error}");
    let mut variables: Vec<(String, OsString)> = told_of_server(link, server, strict_handles)
        .into_iter()
        .map(|(name, value)| (name.to_owned(), value.into()))
        .collect();
    let data = saves_of(home, server);
    fresh(&data, game).map_err(failed)?;
    variables.push((data_variable.to_owned(), data.into()));
    if let (Some(folder), Some(only)) = (&game.switches.mods_folder, &game.switches.only_folder) {
        let ours = ours_alone(home, &game.mods_folders).map_err(failed)?;
        variables.push((folder.clone(), ours.into()));
        variables.push((only.clone(), ON.into()));
    }
    Ok(command(game, variables))
}

/// The start of `game` as the player's launcher made it, answered by this launcher's `link`.
pub(crate) fn as_before(game: &Game, link: &GameLink) -> Command {
    let link = link.session_env().into_iter();
    let variables = link.map(|(name, value)| (name.to_owned(), value.into()));
    command(game, variables.collect())
}

fn command(game: &Game, variables: Vec<(String, OsString)>) -> Command {
    let mut command = crate::platform::program_with_line(
        &game.program,
        arguments(&game.start.command_line),
        &game.start.folder,
    );
    command
        .env_clear()
        .envs(kept(&game.start.environment))
        .envs(variables);
    command
}

/// The player's variables, without another run's of ROME VI.
fn kept(environment: &BTreeMap<String, String>) -> impl Iterator<Item = (&String, &String)> {
    environment.iter().filter(|(name, _)| {
        let name = name.to_ascii_uppercase();
        // Windows' own of the current folders (`=C:`) cannot be set.
        !name.is_empty()
            && !name.starts_with('=')
            && (!name.starts_with(OURS) || name == crate::online::mod_home::HOME_VARIABLE)
    })
}

/// What follows the program on a command line, as Windows splits it: a quoted program ends at the
/// next quote, another at the first space.
fn arguments(line: &str) -> &str {
    let rest = match line.strip_prefix('"') {
        Some(quoted) => quoted.split_once('"').map_or("", |(_, rest)| rest),
        None => line.find([' ', '\t']).map_or("", |at| &line[at..]),
    };
    rest.trim_start_matches([' ', '\t'])
}

/// The saves' folder of `server` in ROME VI's `home`.
fn saves_of(home: &Path, server: &OnlineServer) -> PathBuf {
    let world = server.world.as_str();
    let plain = !world.is_empty() && world.bytes().all(|byte| byte.is_ascii_alphanumeric());
    let folder = if plain { world } else { NO_WORLD };
    framework_home(home).join(SAVES).join(folder)
}

/// An empty saves' folder with a copy of the player's settings of the game: a server's run starts
/// without a story.
fn fresh(data: &Path, game: &Game) -> std::io::Result<()> {
    match std::fs::remove_dir_all(data) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
        _ => std::fs::create_dir_all(data)?,
    }
    let Some(settings) = &game.settings else {
        return Ok(());
    };
    let place = Path::new(&settings.place);
    let normal = |part| matches!(part, Component::Normal(_));
    let inside = !settings.place.is_empty() && place.components().all(normal);
    if inside && settings.file.is_file() {
        let copy = data.join(place);
        if let Some(folder) = copy.parent() {
            std::fs::create_dir_all(folder)?;
        }
        std::fs::copy(&settings.file, copy)?;
    }
    Ok(())
}

/// A mods folder in ROME VI's `home` with a copy of the player's `romevi.dll` and nothing else.
fn ours_alone(home: &Path, mods_folders: &[PathBuf]) -> std::io::Result<PathBuf> {
    let theirs = mods_folders
        .iter()
        .map(|folder| folder.join(OWN_MOD))
        .find(|file| file.is_file())
        .ok_or_else(|| std::io::Error::new(std::io::ErrorKind::NotFound, OWN_MOD))?;
    let folder = home.join(ONLY_OURS);
    std::fs::create_dir_all(&folder)?;
    for entry in std::fs::read_dir(&folder)?.flatten() {
        if !entry.file_name().eq_ignore_ascii_case(OWN_MOD) {
            std::fs::remove_file(entry.path())?;
        }
    }
    let ours = folder.join(OWN_MOD);
    let wanted = std::fs::read(theirs)?;
    if std::fs::read(&ours).ok().as_ref() != Some(&wanted) {
        std::fs::write(ours, wanted)?;
    }
    Ok(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::online::attach::{Settings, Start, Switches};
    use std::ffi::OsStr;

    fn folder(name: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("romevi-attached-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&folder);
        std::fs::create_dir_all(&folder).unwrap();
        folder
    }

    fn game(root: &Path) -> Game {
        let mods = root.join("runtime").join("mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join(OWN_MOD), "ours").unwrap();
        std::fs::write(mods.join("theirs.dll"), "theirs").unwrap();
        let settings = root.join("player").join("title").join("settings.ini");
        std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
        std::fs::write(&settings, "fps = 60").unwrap();
        let environment = [
            ("PATH", "C:\\"),
            ("X_SAVES", "theirs"),
            ("ROMEVI_SERVER", "another run's"),
            ("ROMEVI_MOD_HOME", "D:\\home"),
            ("=C:", "C:\\"),
        ];
        Game {
            program: root.join("runtime").join("runtime.exe"),
            version: root.into(),
            switches: Switches {
                mods_folder: Some("X_MODS".into()),
                only_folder: Some("X_ONLY".into()),
                data_folder: Some("X_SAVES".into()),
            },
            mods_folders: vec![mods],
            settings: Some(Settings {
                file: settings,
                place: "title/settings.ini".into(),
            }),
            start: Start {
                command_line: r#""C:\a b\runtime.exe"  run "C:\the game\game.exe" -x"#.into(),
                folder: root.into(),
                environment: environment
                    .map(|(name, value)| (name.into(), value.into()))
                    .into(),
            },
        }
    }

    fn server(world: &str) -> OnlineServer {
        OnlineServer {
            address: "127.0.0.1:46060".into(),
            id: String::new(),
            world: world.into(),
            name: "A".into(),
            players: 0,
            max_players: 0,
            key: None,
            punch: None,
            listed: None,
        }
    }

    fn variable(command: &Command, name: &str) -> Option<String> {
        let named = |(key, value): (&OsStr, Option<&OsStr>)| {
            (key == name).then(|| value.map(|value| value.to_string_lossy().into_owned()))
        };
        command.get_envs().find_map(named).flatten()
    }

    #[test]
    fn a_start_into_a_server_loads_rome_vi_alone_and_keeps_every_file_as_it_is() {
        let root = folder("server");
        let home = root.join("home");
        let game = game(&root);
        let link = GameLink::idle().unwrap();
        let world = "ab".repeat(16);
        // What another server's run left is gone.
        let saves = home.join("data").join("saves").join(&world);
        std::fs::create_dir_all(&saves).unwrap();
        std::fs::write(saves.join("old"), "").unwrap();
        let command = into_server(&game, &home, &server(&world), &link, true).unwrap();
        assert_eq!(command.get_program(), game.program);
        assert_eq!(command.get_current_dir(), Some(root.as_path()));
        let says = |name: &str| variable(&command, name);
        assert_eq!(says("PATH").as_deref(), Some("C:\\"));
        assert_eq!(says("ROMEVI_SERVER_WORLD"), Some(world));
        assert_eq!(says("ROMEVI_MOD_HOME").as_deref(), Some("D:\\home"));
        assert_eq!(says("X_ONLY").as_deref(), Some("1"));
        assert_eq!(says("X_SAVES"), Some(saves.display().to_string()));
        let files = |folder: &Path| {
            let names = std::fs::read_dir(folder).unwrap().flatten();
            let mut names: Vec<_> = names.map(|entry| entry.file_name()).collect();
            names.sort();
            names
        };
        let mods = PathBuf::from(says("X_MODS").unwrap());
        assert!(mods.starts_with(&home));
        assert_eq!(files(&mods), [OWN_MOD]);
        assert_eq!(files(&saves), ["title"]);
        assert_eq!(
            std::fs::read_to_string(saves.join("title/settings.ini")).unwrap(),
            "fps = 60"
        );
        // The player's own are all there still.
        assert_eq!(files(&game.mods_folders[0]), [OWN_MOD, "theirs.dll"]);
        assert!(game.settings.as_ref().unwrap().file.is_file());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn back_to_single_player_it_starts_as_the_players_launcher_started_it() {
        let root = folder("home");
        let game = game(&root);
        let link = GameLink::idle().unwrap();
        let command = as_before(&game, &link);
        assert_eq!(variable(&command, "X_SAVES").as_deref(), Some("theirs"));
        for ours in ["X_MODS", "X_ONLY", "ROMEVI_SERVER", "ROMEVI_SERVER_WORLD"] {
            assert_eq!(variable(&command, ours), None, "{ours}");
        }
        assert!(variable(&command, "ROMEVI_LAUNCHER_PIPE").is_some());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_runtime_that_cannot_keep_saves_apart_does_not_go_online() {
        let root = folder("saves");
        let mut game = game(&root);
        game.switches.data_folder = None;
        let link = GameLink::idle().unwrap();
        assert!(into_server(&game, &root.join("home"), &server(""), &link, true).is_err());
        assert!(!root.join("home").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn a_settings_place_outside_the_saves_is_passed_over() {
        let root = folder("place");
        let mut game = game(&root);
        for place in ["../up.ini", "/up.ini", ""] {
            game.settings.as_mut().unwrap().place = place.into();
            let data = root.join("data");
            fresh(&data, &game).unwrap();
            assert_eq!(std::fs::read_dir(&data).unwrap().count(), 0, "{place}");
        }
        assert!(!root.join("up.ini").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }

    #[test]
    fn the_arguments_follow_the_program_as_windows_splits_it() {
        assert_eq!(arguments(r#""C:\a b\x.exe" run "g h" "#), r#"run "g h" "#);
        assert_eq!(arguments("x.exe run g"), "run g");
        assert_eq!(arguments("x.exe"), "");
        assert_eq!(arguments(r#""C:\a b\x.exe""#), "");
    }

    #[test]
    fn a_world_is_a_folders_name_or_not_used() {
        let name = |world: &str| {
            let saves = saves_of(Path::new("home"), &server(world));
            saves.file_name().unwrap().to_string_lossy().into_owned()
        };
        assert_eq!(name("ab12"), "ab12");
        for other in ["", "..", "a/b", "a\\b"] {
            assert_eq!(name(other), NO_WORLD);
        }
    }
}
