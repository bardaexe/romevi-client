// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! XInput's unnamed exports, by ordinal, as games that read the Guide button look for them.

fn main() {
    let windows = std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows");
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc");
    if !(windows && msvc) {
        return;
    }
    for (export, ordinal, internal) in [
        ("XInputGetStateEx", 100, "PadBridgeGetStateEx"),
        (
            "XInputWaitForGuideButton",
            101,
            "PadBridgeWaitForGuideButton",
        ),
        (
            "XInputCancelGuideButtonWait",
            102,
            "PadBridgeCancelGuideButtonWait",
        ),
        (
            "XInputPowerOffController",
            103,
            "PadBridgePowerOffController",
        ),
        (
            "XInputGetBaseBusInformation",
            104,
            "PadBridgeGetBaseBusInformation",
        ),
        ("XInputGetCapabilitiesEx", 108, "PadBridgeGetCapabilitiesEx"),
    ] {
        println!("cargo:rustc-cdylib-link-arg=/EXPORT:{export}={internal},@{ordinal},NONAME");
    }
    println!("cargo:rerun-if-changed=build.rs");
}
