// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whose turn it is to speak to Discord. Two of ROME VI's launchers may run on one PC, and Discord
//! would show both: only the one that has the floor connects.

use super::link::Missed;

/// The floor as this program sees it: `Turn` is held while it has it.
pub(super) struct Floor<Turn> {
    take: Box<dyn Fn() -> Option<Turn>>,
    turn: Option<Turn>,
}

impl<Turn> Floor<Turn> {
    /// `take` gives the turn, or none while another program has it.
    pub(super) fn new(take: impl Fn() -> Option<Turn> + 'static) -> Self {
        Self {
            take: Box::new(take),
            turn: None,
        }
    }

    /// Takes the floor if it is free. Whether this program has it.
    pub(super) fn taken(&mut self) -> bool {
        if self.turn.is_none() {
            self.turn = (self.take)();
        }
        self.turn.is_some()
    }

    pub(super) fn give_back(&mut self) {
        self.turn = None;
    }

    /// Connects through `connect` with the floor. Without it Discord counts as not there: it is tried
    /// again later.
    pub(super) fn connect<Link>(
        &mut self,
        connect: impl FnOnce() -> Result<Link, Missed>,
    ) -> Result<Link, Missed> {
        if self.taken() {
            connect()
        } else {
            Err(Missed::NoDiscord)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    /// The one turn there is, given back when dropped.
    struct Turn(Rc<Cell<bool>>);

    impl Drop for Turn {
        fn drop(&mut self) {
            self.0.set(true);
        }
    }

    #[test]
    fn one_program_speaks_and_the_other_after_it() {
        let free = Rc::new(Cell::new(true));
        let program = || {
            let free = free.clone();
            Floor::new(move || free.replace(false).then(|| Turn(free.clone())))
        };
        let (mut beside, mut window) = (program(), program());
        assert!(beside.taken() && beside.taken());
        let refused = window.connect::<()>(|| unreachable!("another speaks"));
        assert!(matches!(refused, Err(Missed::NoDiscord)));
        assert!(beside.connect(|| Ok(())).is_ok());
        // The one beside the game ended.
        drop(beside);
        assert!(window.connect(|| Ok(())).is_ok());
        window.give_back();
        assert!(free.get());
    }
}
