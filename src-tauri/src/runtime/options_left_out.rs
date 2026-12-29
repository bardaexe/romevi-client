// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md). Changed by the ROME VI contributors, 2026.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The options of a settings file ([`super::options_file`]) the window does not offer, and why.

/// Options never offered: `language` is the runtime's own menu's, not a graphics setting. The
/// crowd, the traffic and the rain are the server's to decide: the runtime of ROME VI's builds
/// leaves these three out of play, so every player's world is the same.
const HIDDEN: &[&str] = &["language", "crowd_density", "traffic_density", "rain_fix"];

/// Families of options, by the start of their keys, that need an NVIDIA library the packages do
/// not carry (DLSS 5's neural rendering, Reflex 2's Frame Warp): they would do nothing.
const WITHOUT_LIBRARY: &[&str] = &["neural_rendering", "frame_warp"];

/// Options offered only where the runtime takes the file's frame rate (live settings): an older
/// package's `launch.ps1` pins the frame rate (`LARP_FRAME_RATE`), which wins over the file, and
/// the sync interval only counts without a cap.
const PINNED: &[&str] = &["frame_rate", "sync_interval"];

/// Whether the window leaves an option out; `live`: the package has live settings.
pub(super) fn hidden(key: &str, live: bool) -> bool {
    HIDDEN.contains(&key)
        || WITHOUT_LIBRARY.iter().any(|family| key.starts_with(family))
        || (!live && PINNED.contains(&key))
}
