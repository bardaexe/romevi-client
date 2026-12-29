// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Which of the other mods in the game a start into a server leaves out, and what stays in the way.

use super::Found;

/// How a mod's name begins that the loader of Vice Mods brought: a start by this launcher has none of them.
const OF_VICE_MODS: &str = "vicemods\\";

/// What the player reads for VIper, in place of its files' names.
pub(crate) const VIPER: &str = "VIper";

/// The other mods a start into a server leaves out, of `found`, with VIper as one ([`VIPER`]). `place_of` gives where in the mods folders a file is, and none
/// for one that loads with the game itself; `can`: the runtime can be told to leave its folders out.
pub(super) fn others(
    found: &Found,
    place_of: &dyn Fn(&str) -> Option<String>,
    can: bool,
    runtime: &str,
) -> Result<Vec<String>, String> {
    if !found.vise.is_empty() {
        return Err(msg_str!("VISE is installed in this game's folder. Turn it off in the launcher you started the game with, then start the game again.").into());
    }
    // VIper's file may stay where it is, on any runtime: its switch is in every start into a server.
    let is_vipers = |name: &String| found.viper.contains(name);
    let viper = (found.loaders.iter().any(is_vipers)).then(|| VIPER.to_owned());
    let left_out = (found.loaders.iter())
        .filter(|name| !is_vipers(name))
        .cloned()
        .chain(viper)
        .collect();
    let of_runtime = || {
        (found.loaders.iter()).filter(|name| !name.starts_with(OF_VICE_MODS) && !is_vipers(name))
    };
    if of_runtime().next().is_none() {
        return Ok(left_out);
    }
    let stay: Vec<&str> = (of_runtime().map(String::as_str))
        .filter(|name| place_of(name).is_none())
        .collect();
    if !stay.is_empty() {
        let names = stay.join(", ");
        return Err(msg!("ROME VI cannot leave out {names}, which loads with the game itself. Turn it off in the launcher you started the game with, or remove it from the game runtime's folder, then start the game again."));
    }
    if can {
        return Ok(left_out);
    }
    let places: Vec<String> = of_runtime().filter_map(|name| place_of(name)).collect();
    let files = places.join(", ");
    Err(msg!("On servers ROME VI is the only mod, and {runtime} always loads every mod in its mods folders. Move these files out of there, then start the game again: {files}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mod_is_held_back_only_where_the_start_can_leave_it_out() {
        let names = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.into()).collect() };
        let found = |loaders: &[&str], vise: &[&str]| Found {
            loaders: names(loaders),
            viper: Vec::new(),
            vise: names(vise),
        };
        let place_of = |name: &str| {
            let folder = if name.ends_with(".asi") {
                "D:/more"
            } else {
                "C:/mods"
            };
            name.starts_with("mod").then(|| format!("{folder}/{name}"))
        };
        let asked = |found: &Found| others(found, &place_of, true, "A runtime 1.0");
        assert_eq!(asked(&found(&[], &[])), Ok(vec![]));
        assert_eq!(
            asked(&found(&["mod-a.dll", "mod-b.asi"], &[])),
            Ok(names(&["mod-a.dll", "mod-b.asi"]))
        );
        // One that stays is named alone, and nothing is offered.
        let refused = asked(&found(&["mod-a.dll", "dinput8.dll"], &[])).unwrap_err();
        assert!(refused.contains("dinput8.dll") && !refused.contains("mod-a.dll"));
        assert!(asked(&found(&[], &["vise.ini"]))
            .unwrap_err()
            .starts_with("VISE"));
        // What the loader of Vice Mods brought is not in a start by this launcher, on any runtime.
        let theirs = r"vicemods\plugins\them\menu\menu.dll";
        let of_vice_mods = found(&[theirs], &[]);
        assert_eq!(asked(&of_vice_mods), Ok(names(&[theirs])));
        // A runtime that always loads its folder: the player reads which files to move, each with its folder.
        let never = |found: &Found| others(found, &place_of, false, "A runtime 1.0");
        assert_eq!(never(&found(&[], &[])), Ok(vec![]));
        assert_eq!(never(&of_vice_mods), Ok(names(&[theirs])));
        let refused = never(&found(&["mod-a.dll", "mod-b.asi"], &[])).unwrap_err();
        for part in ["A runtime 1.0", "C:/mods/mod-a.dll", "D:/more/mod-b.asi"] {
            assert!(refused.contains(part), "{refused}");
        }
        // One that loads with the game itself is told as anywhere.
        let refused = never(&found(&["mod-a.dll", "dinput8.dll"], &[])).unwrap_err();
        assert!(refused.contains("dinput8.dll") && !refused.contains("mod-a.dll"));
    }

    #[test]
    fn viper_is_left_out_on_every_runtime_and_named_once() {
        let names = |names: &[&str]| -> Vec<String> { names.iter().map(|&n| n.into()).collect() };
        let viper = ["viper_asi.dll", "version.dll", "viper_core-4711.dll"];
        let mut found = Found {
            loaders: names(&viper),
            viper: names(&viper),
            vise: Vec::new(),
        };
        let place_of = |name: &str| (name == "fps.dll").then(|| format!("C:/mods/{name}"));
        for can in [true, false] {
            let asked = others(&found, &place_of, can, "A runtime 1.0");
            assert_eq!(asked, Ok(names(&[VIPER])));
        }
        // Another mod beside it is judged as without VIper.
        found.loaders.push("fps.dll".into());
        let asked = |can| others(&found, &place_of, can, "A runtime 1.0");
        assert_eq!(asked(true), Ok(names(&["fps.dll", VIPER])));
        let refused = asked(false).unwrap_err();
        assert!(refused.contains("C:/mods/fps.dll") && !refused.contains("viper"));
        // A game that does not tell VIper's files apart is asked as before.
        found.viper.clear();
        let asked = others(&found, &place_of, true, "A runtime 1.0");
        assert!(asked.unwrap_err().contains("viper_asi.dll"));
    }
}
