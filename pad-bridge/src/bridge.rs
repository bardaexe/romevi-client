// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The DLL's XInput functions, the system's XInput behind them, and the threads that read
//! PS pads from HID.
//!
//! Slots: an Xbox pad keeps the slot the system's XInput gives it. PS pads take the free
//! slots in the order they were connected. A scan thread looks for new PS pads and for
//! which slots have an Xbox pad; each PS pad has a reader thread that keeps its latest
//! state and sends the game's rumble. Nothing starts in DllMain: the threads start on the
//! first XInput call.
#![allow(non_snake_case)]
#![allow(clippy::missing_safety_doc)]

use crate::report::{self, Model, Pad, GUIDE};
use hidapi::{BusType, HidApi, HidDevice};
use std::collections::HashSet;
use std::ffi::{c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, Once, OnceLock, PoisonError};
use std::time::Duration;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleHandleExW, GetProcAddress, LoadLibraryW, GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
    GET_MODULE_HANDLE_EX_FLAG_PIN,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const ERROR_SUCCESS: u32 = 0;
const ERROR_BAD_ARGUMENTS: u32 = 160;
const ERROR_DEVICE_NOT_CONNECTED: u32 = 1167;
const ERROR_EMPTY: u32 = 4306;
const XUSER_MAX_COUNT: u32 = 4;

/// How often the scan thread looks for new pads and for Xbox pads.
const SCAN: Duration = Duration::from_millis(750);
/// A reader's wait for a report; a pad in full-report mode sends hundreds a second.
const READ_MS: i32 = 100;
/// Reads without a report before a pad counts as gone (Windows can keep a Bluetooth pad's
/// device after the pad is switched off).
const SILENT_READS: u32 = 20;

#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct XInputGamepad {
    buttons: u16,
    left_trigger: u8,
    right_trigger: u8,
    thumb_lx: i16,
    thumb_ly: i16,
    thumb_rx: i16,
    thumb_ry: i16,
}

#[repr(C)]
pub struct XInputState {
    packet: u32,
    gamepad: XInputGamepad,
}

#[repr(C)]
pub struct XInputVibration {
    left: u16,
    right: u16,
}

#[repr(C)]
pub struct XInputCapabilities {
    kind: u8,
    sub_kind: u8,
    flags: u16,
    gamepad: XInputGamepad,
    vibration: XInputVibration,
}

#[repr(C)]
pub struct XInputCapabilitiesEx {
    caps: XInputCapabilities,
    vendor: u16,
    product: u16,
    version: u16,
    unknown1: u16,
    unknown2: u32,
}

#[repr(C)]
pub struct XInputBattery {
    kind: u8,
    level: u8,
}

type GetState = unsafe extern "system" fn(u32, *mut XInputState) -> u32;
type SetState = unsafe extern "system" fn(u32, *mut XInputVibration) -> u32;
type GetCaps = unsafe extern "system" fn(u32, u32, *mut XInputCapabilities) -> u32;
type Enable = unsafe extern "system" fn(i32);
type Battery = unsafe extern "system" fn(u32, u8, *mut XInputBattery) -> u32;
type Keystroke = unsafe extern "system" fn(u32, u32, *mut c_void) -> u32;
type AudioIds = unsafe extern "system" fn(u32, *mut u16, *mut u32, *mut u16, *mut u32) -> u32;
type WaitGuide = unsafe extern "system" fn(u32, u32, *mut c_void) -> u32;
type OneIndex = unsafe extern "system" fn(u32) -> u32;
type BusInfo = unsafe extern "system" fn(u32, *mut c_void) -> u32;
type GetCapsEx = unsafe extern "system" fn(u32, u32, u32, *mut XInputCapabilitiesEx) -> u32;

/// The system's XInput, loaded by its full path so this DLL never loads itself.
#[derive(Default)]
struct System {
    get_state: Option<GetState>,
    set_state: Option<SetState>,
    get_caps: Option<GetCaps>,
    enable: Option<Enable>,
    battery: Option<Battery>,
    keystroke: Option<Keystroke>,
    audio_ids: Option<AudioIds>,
    get_state_ex: Option<GetState>,
    wait_guide: Option<WaitGuide>,
    cancel_guide: Option<OneIndex>,
    power_off: Option<OneIndex>,
    bus_info: Option<BusInfo>,
    get_caps_ex: Option<GetCapsEx>,
}

fn system() -> &'static System {
    static SYSTEM: OnceLock<System> = OnceLock::new();
    SYSTEM.get_or_init(|| unsafe { load_system() }.unwrap_or_default())
}

unsafe fn load_system() -> Option<System> {
    let mut dir = [0u16; 260];
    let len = GetSystemDirectoryW(dir.as_mut_ptr(), dir.len() as u32) as usize;
    if len == 0 || len >= dir.len() {
        return None;
    }
    let mut path: Vec<u16> = dir[..len].to_vec();
    path.extend("\\xinput1_4.dll".encode_utf16());
    path.push(0);
    let module = LoadLibraryW(path.as_ptr());
    if module.is_null() {
        return None;
    }
    let named = |name: &[u8]| GetProcAddress(module, name.as_ptr());
    let ordinal = |n: usize| GetProcAddress(module, n as *const u8);
    // Each pointer is cast to the signature XInput documents for that export.
    macro_rules! cast {
        ($f:expr) => {
            $f.map(|f| std::mem::transmute(f))
        };
    }
    Some(System {
        get_state: cast!(named(b"XInputGetState\0")),
        set_state: cast!(named(b"XInputSetState\0")),
        get_caps: cast!(named(b"XInputGetCapabilities\0")),
        enable: cast!(named(b"XInputEnable\0")),
        battery: cast!(named(b"XInputGetBatteryInformation\0")),
        keystroke: cast!(named(b"XInputGetKeystroke\0")),
        audio_ids: cast!(named(b"XInputGetAudioDeviceIds\0")),
        get_state_ex: cast!(ordinal(100)),
        wait_guide: cast!(ordinal(101)),
        cancel_guide: cast!(ordinal(102)),
        power_off: cast!(ordinal(103)),
        bus_info: cast!(ordinal(104)),
        get_caps_ex: cast!(ordinal(108)),
    })
}

/// One PS pad, shared by its reader thread and the XInput calls.
struct Slot {
    pad: Mutex<Pad>,
    packet: AtomicU32,
    /// The game's rumble: strong motor in the high byte, weak in the low one.
    rumble: AtomicU32,
    /// Sending reports now; a silent pad keeps its reader but no slot.
    alive: AtomicBool,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The PS pads, in the order they were connected.
static PADS: Mutex<Vec<Arc<Slot>>> = Mutex::new(Vec::new());
/// The slots the system's XInput has a pad in, a bit each.
static XBOX: AtomicU8 = AtomicU8::new(0);
/// XInputEnable: false sends neutral readings and stops the motors.
static ENABLED: AtomicBool = AtomicBool::new(true);

fn start() {
    static START: Once = Once::new();
    START.call_once(|| {
        // The scan and reader threads never stop, so this DLL must never be unloaded: a game
        // that calls FreeLibrary on xinput1_4 (SDL does at shutdown) would otherwise leave
        // them running code that is gone. Pinned, it stays until the process ends.
        unsafe {
            let mut module = std::ptr::null_mut();
            GetModuleHandleExW(
                GET_MODULE_HANDLE_EX_FLAG_PIN | GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS,
                start as *const () as *const u16,
                &mut module,
            );
        }
        // The first look at the Xbox pads happens now, so the game's first call sees them.
        update_xbox();
        let _ = std::thread::Builder::new()
            .name("pad-bridge scan".into())
            .spawn(scan);
    });
}

fn update_xbox() {
    let Some(get_state) = system().get_state else {
        XBOX.store(0, Ordering::Relaxed);
        return;
    };
    let mut mask = 0u8;
    for index in 0..XUSER_MAX_COUNT {
        let mut state = XInputState {
            packet: 0,
            gamepad: XInputGamepad::default(),
        };
        if unsafe { get_state(index, &mut state) } == ERROR_SUCCESS {
            mask |= 1 << index;
        }
    }
    XBOX.store(mask, Ordering::Relaxed);
}

/// The PS pad in XInput slot `index`, if one is there: a slot with an Xbox pad is the
/// system's, and the free ones go to the PS pads that are sending reports, in order.
fn ps_pad(index: u32) -> Option<Arc<Slot>> {
    if index >= XUSER_MAX_COUNT {
        return None;
    }
    let xbox = XBOX.load(Ordering::Relaxed);
    if xbox & (1 << index) != 0 {
        return None;
    }
    let free_before = (0..index).filter(|i| xbox & (1 << i) == 0).count();
    lock(&PADS)
        .iter()
        .filter(|slot| slot.alive.load(Ordering::Relaxed))
        .nth(free_before)
        .cloned()
}

fn scan() {
    let Ok(mut api) = HidApi::new() else {
        return;
    };
    let open: Arc<Mutex<HashSet<CString>>> = Arc::default();
    loop {
        update_xbox();
        if api.refresh_devices().is_ok() {
            for info in api.device_list() {
                if info.vendor_id() != report::SONY {
                    continue;
                }
                let Some(model) = Model::from_product(info.product_id()) else {
                    continue;
                };
                // The gamepad collection only (generic desktop, game pad).
                if info.usage_page() != 0x01 || info.usage() != 0x05 {
                    continue;
                }
                let path = info.path().to_owned();
                if lock(&open).contains(&path) {
                    continue;
                }
                let usb = !matches!(info.bus_type(), BusType::Bluetooth);
                let Ok(device) = api.open_path(&path) else {
                    continue;
                };
                lock(&open).insert(path.clone());
                let open = open.clone();
                let spawned = std::thread::Builder::new()
                    .name("pad-bridge reader".into())
                    .spawn(move || {
                        read(device, model, usb);
                        lock(&open).remove(&path);
                    });
                if spawned.is_err() {
                    // Tried again at the next scan.
                }
            }
        }
        std::thread::sleep(SCAN);
    }
}

/// Reads one pad until its device goes away, and sends it the game's rumble.
fn read(device: HidDevice, model: Model, usb: bool) {
    if !usb {
        // Reading this feature report switches a Bluetooth pad to its full report.
        let (id, len) = model.full_report_feature();
        let mut feature = vec![0u8; len];
        feature[0] = id;
        let _ = device.get_feature_report(&mut feature);
    }
    let slot = Arc::new(Slot {
        pad: Mutex::new(Pad::default()),
        packet: AtomicU32::new(1),
        rumble: AtomicU32::new(0),
        alive: AtomicBool::new(false),
    });
    lock(&PADS).push(slot.clone());
    let mut buf = [0u8; 128];
    let mut silent = 0u32;
    let mut sent_rumble = 0u32;
    let mut seq = 0u8;
    loop {
        match device.read_timeout(&mut buf, READ_MS) {
            Ok(0) => {
                silent += 1;
                if silent >= SILENT_READS {
                    slot.alive.store(false, Ordering::Relaxed);
                }
            }
            Ok(read) => {
                if let Some(pad) = report::parse(&buf[..read], model, usb) {
                    silent = 0;
                    let mut current = lock(&slot.pad);
                    if *current != pad {
                        *current = pad;
                        slot.packet.fetch_add(1, Ordering::Relaxed);
                    }
                    drop(current);
                    slot.alive.store(true, Ordering::Relaxed);
                }
            }
            Err(_) => break,
        }
        let wanted = if slot.alive.load(Ordering::Relaxed) && ENABLED.load(Ordering::Relaxed) {
            slot.rumble.load(Ordering::Relaxed)
        } else {
            0
        };
        if wanted != sent_rumble {
            let out = report::rumble_report(model, usb, (wanted >> 8) as u8, wanted as u8, seq);
            seq = (seq + 1) & 0x0F;
            if device.write(&out).is_ok() {
                sent_rumble = wanted;
            }
        }
    }
    slot.alive.store(false, Ordering::Relaxed);
    lock(&PADS).retain(|other| !Arc::ptr_eq(other, &slot));
}

fn gamepad_of(slot: &Slot, with_guide: bool) -> XInputGamepad {
    if !ENABLED.load(Ordering::Relaxed) {
        return XInputGamepad::default();
    }
    let pad = *lock(&slot.pad);
    XInputGamepad {
        buttons: if with_guide {
            pad.buttons
        } else {
            pad.buttons & !GUIDE
        },
        left_trigger: pad.left_trigger,
        right_trigger: pad.right_trigger,
        thumb_lx: pad.thumb_lx,
        thumb_ly: pad.thumb_ly,
        thumb_rx: pad.thumb_rx,
        thumb_ry: pad.thumb_ry,
    }
}

unsafe fn state(index: u32, out: *mut XInputState, ex: bool) -> u32 {
    start();
    if out.is_null() {
        return ERROR_BAD_ARGUMENTS;
    }
    if let Some(slot) = ps_pad(index) {
        *out = XInputState {
            packet: slot.packet.load(Ordering::Relaxed),
            gamepad: gamepad_of(&slot, ex),
        };
        return ERROR_SUCCESS;
    }
    let system = system();
    match if ex {
        system.get_state_ex.or(system.get_state)
    } else {
        system.get_state
    } {
        Some(system_function) => system_function(index, out),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

fn gamepad_caps() -> XInputCapabilities {
    XInputCapabilities {
        kind: 1,     // XINPUT_DEVTYPE_GAMEPAD
        sub_kind: 1, // XINPUT_DEVSUBTYPE_GAMEPAD
        flags: 0,
        gamepad: XInputGamepad {
            buttons: 0xF3FF,
            left_trigger: 0xFF,
            right_trigger: 0xFF,
            thumb_lx: -64,
            thumb_ly: -64,
            thumb_rx: -64,
            thumb_ry: -64,
        },
        vibration: XInputVibration {
            left: 0xFFFF,
            right: 0xFFFF,
        },
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetState(index: u32, out: *mut XInputState) -> u32 {
    state(index, out, false)
}

/// Ordinal 100 (XInputGetStateEx): the same with the Guide button.
#[no_mangle]
pub unsafe extern "system" fn PadBridgeGetStateEx(index: u32, out: *mut XInputState) -> u32 {
    state(index, out, true)
}

#[no_mangle]
pub unsafe extern "system" fn XInputSetState(index: u32, vibration: *mut XInputVibration) -> u32 {
    start();
    if let Some(slot) = ps_pad(index) {
        if vibration.is_null() {
            return ERROR_BAD_ARGUMENTS;
        }
        let motors = &*vibration;
        let value = u32::from(motors.left >> 8) << 8 | u32::from(motors.right >> 8);
        slot.rumble.store(value, Ordering::Relaxed);
        return ERROR_SUCCESS;
    }
    match system().set_state {
        Some(system_function) => system_function(index, vibration),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetCapabilities(
    index: u32,
    flags: u32,
    out: *mut XInputCapabilities,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        if out.is_null() {
            return ERROR_BAD_ARGUMENTS;
        }
        *out = gamepad_caps();
        return ERROR_SUCCESS;
    }
    match system().get_caps {
        Some(system_function) => system_function(index, flags, out),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// Ordinal 108 (XInputGetCapabilitiesEx). A PS pad shows as a wired Xbox 360 pad.
#[no_mangle]
pub unsafe extern "system" fn PadBridgeGetCapabilitiesEx(
    unknown: u32,
    index: u32,
    flags: u32,
    out: *mut XInputCapabilitiesEx,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        if out.is_null() {
            return ERROR_BAD_ARGUMENTS;
        }
        *out = XInputCapabilitiesEx {
            caps: gamepad_caps(),
            vendor: 0x045E,
            product: 0x028E,
            version: 0x0114,
            unknown1: 0,
            unknown2: 0,
        };
        return ERROR_SUCCESS;
    }
    match system().get_caps_ex {
        Some(system_function) => system_function(unknown, index, flags, out),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputEnable(enable: i32) {
    start();
    ENABLED.store(enable != 0, Ordering::Relaxed);
    if let Some(system_enable) = system().enable {
        system_enable(enable);
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetBatteryInformation(
    index: u32,
    device: u8,
    out: *mut XInputBattery,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        if out.is_null() {
            return ERROR_BAD_ARGUMENTS;
        }
        // The gamepad shows as wired and full; it has no headset here.
        *out = if device == 0 {
            XInputBattery {
                kind: 0x01,
                level: 0x03,
            }
        } else {
            XInputBattery {
                kind: 0x00,
                level: 0x00,
            }
        };
        return ERROR_SUCCESS;
    }
    match system().battery {
        Some(system_function) => system_function(index, device, out),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetKeystroke(
    index: u32,
    reserved: u32,
    out: *mut c_void,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        return ERROR_EMPTY;
    }
    match system().keystroke {
        Some(system_function) => system_function(index, reserved, out),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

#[no_mangle]
pub unsafe extern "system" fn XInputGetAudioDeviceIds(
    index: u32,
    render: *mut u16,
    render_count: *mut u32,
    capture: *mut u16,
    capture_count: *mut u32,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        for count in [render_count, capture_count] {
            if !count.is_null() {
                *count = 0;
            }
        }
        return ERROR_SUCCESS;
    }
    match system().audio_ids {
        Some(system_function) => {
            system_function(index, render, render_count, capture, capture_count)
        }
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// Ordinal 101 (XInputWaitForGuideButton).
#[no_mangle]
pub unsafe extern "system" fn PadBridgeWaitForGuideButton(
    index: u32,
    flags: u32,
    listen: *mut c_void,
) -> u32 {
    start();
    if ps_pad(index).is_some() {
        return ERROR_DEVICE_NOT_CONNECTED;
    }
    match system().wait_guide {
        Some(system_function) => system_function(index, flags, listen),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// Ordinal 102 (XInputCancelGuideButtonWait).
#[no_mangle]
pub unsafe extern "system" fn PadBridgeCancelGuideButtonWait(index: u32) -> u32 {
    start();
    match system().cancel_guide {
        Some(system_function) if ps_pad(index).is_none() => system_function(index),
        _ => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// Ordinal 103 (XInputPowerOffController): a PS pad stays on.
#[no_mangle]
pub unsafe extern "system" fn PadBridgePowerOffController(index: u32) -> u32 {
    start();
    if ps_pad(index).is_some() {
        return ERROR_SUCCESS;
    }
    match system().power_off {
        Some(system_function) => system_function(index),
        None => ERROR_DEVICE_NOT_CONNECTED,
    }
}

/// Ordinal 104 (XInputGetBaseBusInformation).
#[no_mangle]
pub unsafe extern "system" fn PadBridgeGetBaseBusInformation(index: u32, out: *mut c_void) -> u32 {
    start();
    match system().bus_info {
        Some(system_function) if ps_pad(index).is_none() => system_function(index, out),
        _ => ERROR_DEVICE_NOT_CONNECTED,
    }
}
