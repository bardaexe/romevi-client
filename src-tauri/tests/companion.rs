// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The launcher beside a game another launcher started, end to end (docs/ROMEVI-MOD.md): the real
//! `romevi social --game`, the server of the launcher's own tests, a portal that knows one ticket, a Discord
//! of its own,
//! and two stand-ins that are this very program under another name: the game runtime with ROME VI in
//! it (`runtime.exe`), and the overlay's program (`romevi-nui.exe`), which presses the player's
//! buttons.
//!
//! The game starts in single player with another mod. A join is refused with it, the player agrees to
//! leave it out, the game starts again on the server with ROME VI alone and joins; Leave starts it as
//! it was. Nothing of the runtime's, the other mod's or the player's saves changes.
//!
//! It needs a launcher that takes this test's key and the program of the launcher's own tests, so by
//! itself it is passed over:
//!
//! ```text
//! ROMEVI_MOD_KEY=<the key it names> ROMEVI_TEST_SERVER=<deps\romevi-....exe> cargo test --test companion
//! ```

#[cfg(windows)]
#[path = "companion/discord.rs"]
mod discord;
#[cfg(windows)]
#[path = "companion/stand_ins.rs"]
mod stand_ins;
#[cfg(windows)]
#[path = "companion/whole.rs"]
mod whole;

fn main() {
    #[cfg(windows)]
    {
        let program = std::env::current_exe().unwrap();
        match program.file_stem().and_then(|stem| stem.to_str()) {
            Some(stand_ins::GAME) => stand_ins::game(),
            Some(stand_ins::OVERLAY) => stand_ins::overlay(),
            _ => whole::run(&program),
        }
    }
}
