// Copyright (c) 2026 ROME VI and the ROME VI contributors.
// SPDX-License-Identifier: LicenseRef-ROMEVI-1.0

//! The microphones and speakers Settings › Voice offers: Windows' active capture and render
//! endpoints, each with its endpoint id (what the game opens it by) and its name. Elsewhere
//! there are none, and the game uses the system's default.

use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// How long a listing is shown before the system is asked again (Settings is drawn often).
const LIST_FRESH: Duration = Duration::from_secs(3);

/// The last listing, and when it was made.
static LISTED: Mutex<Option<(Instant, AudioDevices)>> = Mutex::new(None);

/// One microphone or set of speakers.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub(crate) struct AudioDevice {
    pub(crate) id: String,
    pub(crate) name: String,
}

/// The devices there are now.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub(crate) struct AudioDevices {
    pub(crate) inputs: Vec<AudioDevice>,
    pub(crate) outputs: Vec<AudioDevice>,
}

/// The active microphones and speakers, listed again at most every [`LIST_FRESH`].
pub(crate) fn audio_devices() -> AudioDevices {
    let Ok(mut listed) = LISTED.lock() else {
        return list_now();
    };
    match listed.as_ref() {
        Some((at, devices)) if at.elapsed() < LIST_FRESH => devices.clone(),
        _ => {
            let devices = list_now();
            *listed = Some((Instant::now(), devices.clone()));
            devices
        }
    }
}

/// The active microphones and speakers now; empty lists when the system says nothing.
fn list_now() -> AudioDevices {
    // Tests see none, so what they pin does not depend on the PC's devices.
    #[cfg(all(windows, not(test)))]
    {
        windows_list::devices()
    }
    #[cfg(any(not(windows), test))]
    {
        AudioDevices::default()
    }
}

#[cfg(all(windows, not(test)))]
mod windows_list {
    use super::{AudioDevice, AudioDevices};
    use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
    use windows::Win32::Media::Audio::{
        eCapture, eRender, EDataFlow, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE,
    };
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_MULTITHREADED, STGM_READ,
    };

    pub(super) fn devices() -> AudioDevices {
        // SAFETY: COM is started for this thread and ended below when it was started here.
        let started = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) }.is_ok();
        let devices = AudioDevices {
            inputs: list(eCapture).unwrap_or_default(),
            outputs: list(eRender).unwrap_or_default(),
        };
        if started {
            // SAFETY: balances the successful CoInitializeEx above, on the same thread.
            unsafe { CoUninitialize() };
        }
        devices
    }

    fn list(flow: EDataFlow) -> windows::core::Result<Vec<AudioDevice>> {
        // SAFETY: COM calls on interfaces this function holds; every string Windows allocates
        // is copied, then freed with CoTaskMemFree.
        unsafe {
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let collection = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE)?;
            let mut found = Vec::new();
            for index in 0..collection.GetCount()? {
                let device = collection.Item(index)?;
                let raw = device.GetId()?;
                let id = raw.to_string().unwrap_or_default();
                CoTaskMemFree(Some(raw.0 as *const _));
                let name = device
                    .OpenPropertyStore(STGM_READ)
                    .and_then(|store| store.GetValue(&PKEY_Device_FriendlyName))
                    .map(|value| value.to_string())
                    .unwrap_or_default();
                if !id.is_empty() {
                    found.push(AudioDevice { id, name });
                }
            }
            Ok(found)
        }
    }
}
