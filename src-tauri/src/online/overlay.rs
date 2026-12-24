// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The overlay in the game, as the game asks for it on its pipe (`social`, once a
//! second and at once when the player opens it): the key that opens it, how many messages wait,
//! and the names of the two links to the program that draws it. That program is the launcher's to
//! start and to answer (`window/social`): what the overlay shows never goes through the game.
//!
//! The game learns no more than this: a number and two random names, no friend, message or token.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{json, Value};

/// The messages that wait are counted again when something happened ([`super::live::mark`]), and
/// after this long anyway: what the player reads in a browser is not told. Only while the overlay's
/// program does not run, which hears of them itself.
const LOOK_EVERY: Duration = Duration::from_secs(600);
/// The least time between two counts, however much is said.
const LOOK_AT_MOST: Duration = Duration::from_secs(5);
/// Nothing waits, or nobody can say.
const UNREAD_NONE: u32 = 0;

/// What the game asks for: the overlay's program is to run now, and its frame's size.
#[derive(Clone, Copy, Debug, Deserialize)]
pub(crate) struct Ask {
    pub start: bool,
    pub width: u32,
    pub height: u32,
}

/// The overlay's program, as the launcher has it now.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Host {
    /// The names its picture and its input pipe are opened by, while it runs.
    pub links: Option<(String, String)>,
    /// Why it does not run, for the player who opens it.
    pub problem: Option<String>,
}

/// The window's side of the program: starts it when asked to and says how it is, and ends it with
/// the game.
pub(crate) trait Program: Send + Sync {
    fn asked(&self, ask: Ask) -> Host;
    fn end(&self);
}

static PROGRAM: Mutex<Option<Box<dyn Program>>> = Mutex::new(None);
/// The key, its name and the pad's buttons ([`set_keys`]).
static KEYS: Mutex<Option<(u32, String, u32)>> = Mutex::new(None);
/// The player has it as a panel ([`set_compact`]).
static COMPACT: AtomicBool = AtomicBool::new(false);
/// The running game's package, whose `romevi-nui.exe` draws the overlay.
static PACKAGE: Mutex<Option<Package>> = Mutex::new(None);

/// Where the overlay's program is.
#[derive(Clone, Debug)]
enum Package {
    /// In the package of a game this launcher starts.
    Own(PathBuf),
    /// In the version of ROME VI that is in a game another launcher started.
    Mod(PathBuf),
}

/// The program in either.
const OVERLAY_PROGRAM: &str = "framework/nui/romevi-nui.exe";
/// A small program that starts it as it would start itself, in packages that have one: the large one
/// is loaded once then, which counts while a game keeps every core busy.
const OVERLAY_STARTER: &str = "framework/nui/romevi-nui-start.exe";

/// The launcher's window brings the overlay's program. Without one (the command
/// line) a game is told there is no overlay.
pub(crate) fn set_program(program: impl Program + 'static) {
    *lock(&PROGRAM) = Some(Box::new(program));
}

/// What opens the overlay, from the saved settings at start and at each change.
pub(crate) fn set_keys(key: u32, name: &str, pad_buttons: u32) {
    *lock(&KEYS) = Some((key, name.to_owned(), pad_buttons));
}

/// Whether the player has the overlay as a panel instead of over the whole screen, from the saved
/// settings at start and at each change.
pub(crate) fn set_compact(compact: bool) {
    COMPACT.store(compact, Ordering::Release);
}

pub(crate) fn is_compact() -> bool {
    COMPACT.load(Ordering::Acquire)
}

/// A game that runs, for as long as this is held: its overlay's program is of its package, and
/// ends with it.
pub(crate) struct Playing;

impl Playing {
    pub(crate) fn from(package: PathBuf) -> Self {
        *lock(&PACKAGE) = Some(Package::Own(package));
        Self
    }

    /// A game another launcher started, with the version of ROME VI in `folder`.
    pub(super) fn as_a_mod(folder: PathBuf) -> Self {
        *lock(&PACKAGE) = Some(Package::Mod(folder));
        Self
    }
}

impl Drop for Playing {
    fn drop(&mut self) {
        *lock(&PACKAGE) = None;
        if let Some(program) = lock(&PROGRAM).as_ref() {
            program.end();
        }
    }
}

/// Whether a game runs.
pub(super) fn has_game() -> bool {
    lock(&PACKAGE).is_some()
}

/// The running game's program for the overlay. One of a version in ROME VI's home only when it is
/// as signed: that folder is not one this launcher installs its builds in.
pub(crate) fn program() -> Result<PathBuf, String> {
    let package = lock(&PACKAGE).clone();
    package.ok_or(msg_str!("the game has ended"))?.program()
}

impl Package {
    fn program(self) -> Result<PathBuf, String> {
        match self {
            Package::Own(folder) => {
                let at = |path: &str| {
                    path.split('/')
                        .fold(folder.clone(), |at, part| at.join(part))
                };
                let starter = at(OVERLAY_STARTER);
                Ok(if starter.is_file() {
                    starter
                } else {
                    at(OVERLAY_PROGRAM)
                })
            }
            // Both are looked at, as the starter runs the other. One that is not as signed is not used.
            Package::Mod(folder) => {
                let program = super::mod_home::checked(&folder, OVERLAY_PROGRAM)?;
                Ok(super::mod_home::checked(&folder, OVERLAY_STARTER).unwrap_or(program))
            }
        }
    }
}

fn lock<Held>(held: &Mutex<Held>) -> std::sync::MutexGuard<'_, Held> {
    held.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// How often the overlay was called up ([`call_up`]).
static CALLED_UP: AtomicU64 = AtomicU64::new(0);

/// The game opens the overlay as if the player had pressed its key: they pressed Join in Discord, and
/// see there what comes of it. Never on a server's word.
pub(crate) fn call_up() {
    CALLED_UP.fetch_add(1, Ordering::AcqRel);
}

/// The game's request answered; refused where there is no overlay, which the game takes as having
/// none for its whole run.
pub(super) fn answer(ask: Ask) -> Result<Value, String> {
    let Some((key, key_name, pad_buttons)) = lock(&KEYS).clone() else {
        return Err(msg_str!("This launcher has no overlay.").into());
    };
    let host = match lock(&PROGRAM).as_ref() {
        Some(program) => program.asked(ask),
        None => return Err(msg_str!("This launcher has no overlay.").into()),
    };
    let unread = if host.links.is_some() {
        UNREAD_NONE
    } else {
        waiting()
    };
    let (picture, input) = host.links.unzip();
    Ok(json!({
        "key": key,
        "keyName": key_name,
        "padButtons": pad_buttons,
        "unread": unread,
        "picture": picture,
        "input": input,
        "problem": host.problem,
        // The shape the game draws its opening in, before there is a page.
        "compact": is_compact(),
        // Its words in the player's language; the game has the English of any left out.
        "text": opening(),
        "rtl": crate::core::i18n::current().is_some_and(|pack| pack.rtl),
        // The game opens it when this grew since its last look.
        "open": CALLED_UP.load(Ordering::Acquire),
    }))
}

/// The words of the overlay's opening, which the game draws itself. `{key}` stays for the game to
/// put its key sign there.
fn opening() -> Value {
    use crate::core::i18n::localize;
    json!({
        "opening.title": localize(msg_str!("Opening ROME VI")),
        "opening.slow": localize(msg_str!(
            "This is taking longer than usual. The game may still be preparing its shaders."
        )),
        "opening.waiting": localize(msg_str!("Waiting for the ROME VI launcher to start.")),
        "opening.cancel": localize(&msg!("{key} to cancel", key = "{key}")),
        "opening.failed": localize(msg_str!("ROME VI did not open")),
        "opening.late": localize(msg_str!(
            "It took too long. The game may still be busy preparing its shaders. Try again in a moment."
        )),
        "opening.ended": localize(msg_str!(
            "The part of ROME VI that draws this page closed unexpectedly."
        )),
        "opening.again": localize(msg_str!("Try again")),
        "opening.close": localize(msg_str!("Close")),
    })
}

/// When the messages were counted last, and what had happened by then.
struct Counted {
    at: Instant,
    mark: Option<u64>,
}

impl Counted {
    /// Whether to count again, now that `mark` happened.
    fn is_old(&self, mark: Option<u64>) -> bool {
        let old = self.at.elapsed();
        old >= LOOK_EVERY || (self.mark != mark && old >= LOOK_AT_MOST)
    }
}

/// How many messages wait unread, as last heard; counted again on a thread of its own when that
/// is due, so the game's request is answered at once.
fn waiting() -> u32 {
    static COUNT: AtomicU32 = AtomicU32::new(0);
    static LOOKING: AtomicBool = AtomicBool::new(false);
    static COUNTED: Mutex<Option<Counted>> = Mutex::new(None);
    let mark = super::live::mark();
    let due = lock(&COUNTED)
        .as_ref()
        .is_none_or(|counted| counted.is_old(mark));
    if due && !LOOKING.swap(true, Ordering::AcqRel) {
        std::thread::spawn(move || {
            COUNT.store(
                super::social::unread().unwrap_or(UNREAD_NONE),
                Ordering::Release,
            );
            let at = Instant::now();
            *lock(&COUNTED) = Some(Counted { at, mark });
            LOOKING.store(false, Ordering::Release);
        });
    }
    COUNT.load(Ordering::Acquire)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_build_of_this_launcher_needs_no_key_for_its_overlay() {
        // A package made on this PC has no manifest, and a test build of the launcher no key.
        let folder = std::env::temp_dir().join("romevi-no-manifest-here");
        let program = folder.join("framework").join("nui").join("romevi-nui.exe");
        assert_eq!(Package::Own(folder.clone()).program(), Ok(program));
        // With the small starter in the package, that one is run.
        let with_starter =
            std::env::temp_dir().join(format!("romevi-starter-{}", std::process::id()));
        let starter = with_starter
            .join("framework")
            .join("nui")
            .join("romevi-nui-start.exe");
        std::fs::create_dir_all(starter.parent().unwrap()).unwrap();
        std::fs::write(&starter, "").unwrap();
        assert_eq!(Package::Own(with_starter.clone()).program(), Ok(starter));
        std::fs::remove_dir_all(with_starter).unwrap();
        assert!(Package::Mod(folder).program().is_err());
    }

    #[test]
    fn the_messages_are_counted_when_something_happened() {
        let counted = |seconds: u64| Counted {
            at: Instant::now()
                .checked_sub(Duration::from_secs(seconds))
                .expect("a clock that ran for a while"),
            mark: Some(3),
        };
        assert!(!counted(30).is_old(Some(3)));
        assert!(counted(30).is_old(Some(4)));
        assert!(!counted(1).is_old(Some(4)), "not at every word");
        assert!(counted(600).is_old(Some(3)));
    }

    #[test]
    fn the_game_gets_the_key_and_two_names_and_nothing_else() {
        set_keys(0x24, "Home", 0x3000);
        struct Started;
        impl Program for Started {
            fn asked(&self, ask: Ask) -> Host {
                Host {
                    links: ask.start.then(|| ("picture".into(), "input".into())),
                    problem: None,
                }
            }
            fn end(&self) {}
        }
        set_program(Started);
        let mut answer = answer(Ask {
            start: true,
            width: 1920,
            height: 1080,
        })
        .unwrap();
        // The opening's words, with the key's place left for the game.
        let text = answer.as_object_mut().unwrap().remove("text").unwrap();
        assert_eq!(text["opening.title"], "Opening ROME VI");
        assert!(text["opening.cancel"].as_str().unwrap().contains("{key}"));
        assert_eq!(
            answer,
            json!({ "key": 36, "keyName": "Home", "padButtons": 0x3000, "unread": 0,
                    "picture": "picture", "input": "input", "problem": null, "compact": false, "rtl": false, "open": 0 })
        );
        call_up();
        let ask = Ask {
            start: false,
            width: 1920,
            height: 1080,
        };
        assert_eq!(super::answer(ask).unwrap()["open"], 1);
    }
}
