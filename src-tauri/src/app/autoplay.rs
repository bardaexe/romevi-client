// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Play on open (#313): with the setting on, a plain start of the launcher offers to play the
//! game played last (or the only one installed), after a short countdown the window shows with
//! Cancel. Never for a start with arguments (the updater's restart, `--fix`, a check): those
//! were started for something else.

use crate::app::App;
use crate::core::dirs::target_dir;
/// Where play on open is.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) enum Autoplay {
    /// Off, done, or cancelled.
    #[default]
    Off,
    /// Waiting for the project list to choose the game.
    Armed,
    /// The game the window counts down to.
    Chosen(String),
}

/// Whether the launcher was started with no arguments (old macOS adds a `-psn_` one of its own).
pub(crate) fn plain_start(mut args: impl Iterator<Item = String>) -> bool {
    args.next();
    args.all(|arg| arg.starts_with("-psn_"))
}

/// The game to play: the one played last; with none played yet, the only one there is.
/// `candidates` are the installed games that can play now, with when each last ran.
pub(crate) fn choose(candidates: &[(String, Option<u64>)]) -> Option<String> {
    candidates
        .iter()
        .filter(|(_, ran)| ran.is_some())
        .max_by_key(|(_, ran)| *ran)
        .or(match candidates {
            [only] => Some(only),
            _ => None,
        })
        .map(|(repo, _)| repo.clone())
}

/// When `repo`'s installed build last ran, in Unix seconds.
pub(crate) fn last_run(repo: &str) -> Option<u64> {
    crate::projects::build_activity::BuildActivity::read(&target_dir(repo)).and_then(|a| a.last_run)
}

impl App {
    /// At the window's start: arms play on open when the setting is on and nothing else
    /// started the launcher.
    pub(crate) fn arm_autoplay(&mut self, plain: bool) {
        if plain && self.settings.saved.play_on_open {
            self.jobs.autoplay = Autoplay::Armed;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::actions::PlayAction;
    use crate::api::Action;
    use crate::core::notify::Ctx;
    use crate::settings::Saved;

    fn args(list: &[&str]) -> impl Iterator<Item = String> {
        list.iter()
            .map(|a| a.to_string())
            .collect::<Vec<_>>()
            .into_iter()
    }

    #[test]
    fn only_a_start_without_arguments_plays() {
        assert!(plain_start(args(&["romevi.exe"])));
        assert!(plain_start(args(&["romevi", "-psn_0_12345"])));
        assert!(!plain_start(args(&["romevi.exe", "--updated"])));
        assert!(!plain_start(args(&["romevi.exe", "--fix", "a/b"])));
        assert!(!plain_start(args(&["romevi.exe", "--dump-snapshot"])));
        // Developer mode's entry points (cli.rs) never start a game either.
        assert!(!plain_start(args(&["romevi.exe", "cli", "status"])));
        assert!(!plain_start(args(&["romevi.exe", "--dev-run", "a/b"])));
        assert!(!plain_start(args(&["romevi.exe", "--runtime-deps"])));
    }

    #[test]
    fn the_last_played_wins_else_the_only_one() {
        let pick = |list: &[(&str, Option<u64>)]| {
            choose(
                &list
                    .iter()
                    .map(|(r, t)| (r.to_string(), *t))
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            pick(&[("a/a", Some(5)), ("b/b", Some(9)), ("c/c", None)]).as_deref(),
            Some("b/b")
        );
        assert_eq!(pick(&[("a/a", None)]).as_deref(), Some("a/a"));
        assert_eq!(pick(&[("a/a", None), ("b/b", None)]), None);
        assert_eq!(pick(&[]), None);
    }

    #[cfg(feature = "updater")]
    #[test]
    fn the_setting_and_a_plain_start_arm_it() {
        let mut app = App::without_background(Ctx::new(|| {}), Saved::default());
        app.arm_autoplay(true);
        assert_eq!(app.jobs.autoplay, Autoplay::Off, "off by default");
        app.settings.saved.play_on_open = true;
        app.arm_autoplay(false);
        assert_eq!(
            app.jobs.autoplay,
            Autoplay::Off,
            "not for a start with arguments"
        );
        app.arm_autoplay(true);
        assert_eq!(app.jobs.autoplay, Autoplay::Armed);
        app.act(Action::Play(PlayAction::CancelAutoplay)).unwrap();
        assert_eq!(app.jobs.autoplay, Autoplay::Off);
    }
}
