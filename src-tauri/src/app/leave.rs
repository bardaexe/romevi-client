// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! Leaving a server in ROME VI's own game build, which plays on servers alone: the game covers its
//! screen and closes, and the launcher comes to the front, where the player was when they joined. The
//! player presses one button and is asked nothing. A game another launcher started goes back to its
//! own single player instead ([`crate::app::attached`]).

use std::sync::{Arc, Mutex};

use crate::app::job::Job;
use crate::app::switch::close_for;
use crate::core::notify::Ctx;
use crate::online::switch::Way;
use crate::play::online_play::{Going, Next};

/// Starts leaving: the button reads "Leaving ..." at once, and the rest happens on a thread of its own.
/// Refused while the game is on its way somewhere, or on no server.
pub(crate) fn begin(job: &Arc<Mutex<Job>>, ctx: &Ctx) -> Result<(), String> {
    let from = {
        let mut locked = job.lock().unwrap();
        let on = locked.play.online.as_mut().filter(|online| !online.left);
        let online = on.ok_or(msg_str!("The game is not on a server."))?;
        if online.going.is_some() {
            return Err(
                msg_str!("The game is already switching servers. Wait for it to finish.").into(),
            );
        }
        online.going = Some(Going::Home);
        let from = online.server.name.clone();
        online.control.queue_leave(Way::Restart);
        let line = format!("Leaving {from}: the game closes.");
        locked.state.log.push(line);
        from
    };
    let (job, ctx) = (job.clone(), ctx.clone());
    std::thread::spawn(move || {
        close_for(&job, &ctx, Next::Launcher, &msg!("Leaving {from}"));
    });
    Ok(())
}

/// Leaves the server with this key for `reason`, which the player reads: its mods may not be used any more.
pub(crate) fn for_mods(job: &Arc<Mutex<Job>>, ctx: &Ctx, key: &str, reason: String) {
    {
        let mut locked = job.lock().unwrap();
        let online = locked.play.online.as_mut().filter(|online| !online.left);
        let there = online.filter(|on| crate::play::asset_ask::key_of(&on.server) == key);
        let Some(online) = there else {
            return;
        };
        online.refused(reason.clone());
        locked.state.log.push(reason);
    }
    let _ = begin(job, ctx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_game_on_no_server_has_none_to_leave() {
        let job = Arc::<Mutex<Job>>::default();
        assert!(begin(&job, &Ctx::new(|| {})).is_err());
        assert!(job.lock().unwrap().play.after_exit.is_none());
    }
}
