// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! What a download asks of the one it runs for: whether it was stopped, and to say that it waits.
//! They belong to the thread, so a job sets them once for every download its steps make.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long a download that nobody can stop goes on without a byte.
const PATIENCE: Duration = Duration::from_secs(10 * 60);

/// Tells the one a download runs for that it waits, and why, or that it goes on.
type Waits = Box<dyn Fn(Option<&str>)>;

pub(crate) struct Hooks {
    /// Whether the player stopped it.
    pub stopped: Box<dyn Fn() -> bool>,
    /// It waits for the connection, and why; none: bytes come (again).
    pub waits: Waits,
    /// A download began or ended: Stop works in between.
    pub downloading: Box<dyn Fn(bool)>,
    /// How long it goes on without a byte; none: until it is stopped.
    pub patience: Option<Duration>,
}

impl Default for Hooks {
    fn default() -> Self {
        Self {
            stopped: Box::new(|| false),
            waits: Box::new(|_| {}),
            downloading: Box::new(|_| {}),
            patience: Some(PATIENCE),
        }
    }
}

thread_local! {
    static HOOKS: RefCell<Rc<Hooks>> = RefCell::default();
}

/// Runs `work` with `hooks` for each download it makes on this thread.
pub(crate) fn hooked<R>(hooks: Hooks, work: impl FnOnce() -> R) -> R {
    /// Puts back what was there, however `work` ends.
    struct Before(Rc<Hooks>);
    impl Drop for Before {
        fn drop(&mut self) {
            HOOKS.with(|now| now.replace(self.0.clone()));
        }
    }
    let _before = Before(HOOKS.with(|now| now.replace(Rc::new(hooks))));
    work()
}

pub(super) fn with<R>(work: impl FnOnce(&Hooks) -> R) -> R {
    let hooks = HOOKS.with(|now| now.borrow().clone());
    work(&hooks)
}
