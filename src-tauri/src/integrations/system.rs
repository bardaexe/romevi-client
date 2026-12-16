// Copyright (c) the VILauncher and Mandyhub authors (NOTICE.md).
// SPDX-License-Identifier: GPL-3.0-or-later

//! The player's PC, looked at once in the background when the launcher
//! starts: the processor, the graphics cards (with their video memory) and
//! the system memory, so the window can say whether a build is likely to run
//! here and which builds to recommend.
//!
//! On Windows one hidden PowerShell call answers everything; elsewhere
//! (development only) the memory is read and the graphics list stays short.

use serde::Serialize;

/// What the window gets (`SystemInfo` in src/lib/types.ts).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub(crate) struct SystemInfo {
    pub gpus: Vec<Gpu>,
    pub ram_gb: Option<f64>,
    /// The processor's name, as Windows writes it ("AMD Ryzen 7 5800X 8-Core Processor").
    pub cpu: Option<String>,
    /// Logical processors (threads), summed over every socket.
    pub cpu_cores: Option<u32>,
    /// Running under Rosetta 2 on Apple silicon (a translated process).
    #[serde(default)]
    pub translated: bool,
    /// Windows only: the most memory the system can promise to programs (RAM plus page
    /// file), in GB. None elsewhere, and when Windows does not say.
    #[serde(default)]
    pub commit_limit_gb: Option<f64>,
    /// Windows only: the memory promised to programs right now, in GB.
    #[serde(default)]
    pub commit_used_gb: Option<f64>,
    /// Windows only: the build number (e.g. 22631). Read by known_problems.rs for advice
    /// conditions; not sent to the window.
    #[serde(skip)]
    pub os_build: Option<u32>,
    /// The graphics drivers' versions, by card name, where the system says.
    #[serde(skip)]
    pub drivers: Vec<(String, String)>,
    /// The OS version: `10.0.26100` on Windows, the macOS version, the Linux kernel's release.
    #[serde(default)]
    pub os_version: Option<String>,
    /// What the main card's Direct3D 12 offers (mesh shaders, GPU upload heaps, shader model)
    /// and the Windows build, for builds that need them (src/lib/hardware.ts). Unknown off Windows.
    #[serde(default)]
    pub graphics: Option<crate::platform::GraphicsFeatures>,
}

impl SystemInfo {
    /// The driver version of the card named `name`.
    pub(crate) fn driver_of(&self, name: &str) -> Option<String> {
        self.drivers
            .iter()
            .find(|(card, _)| card == name)
            .map(|(_, version)| version.clone())
    }
}

/// The room a build's author's peak commit needs under the commit limit, in GB. A judgement
/// call, to be agreed by the team: 4 GiB keeps a little for the system and the launcher on
/// top of the peak; the commit pressure that failed on 32 GB PCs left under 1 GB free.
pub(crate) const COMMIT_MARGIN_GB: f64 = 4.0;

/// Whether a commit limit leaves no room for a peak commit plus `COMMIT_MARGIN_GB`.
pub(crate) fn commit_short(limit_gb: f64, peak_gb: f64) -> bool {
    limit_gb < peak_gb + COMMIT_MARGIN_GB
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct Gpu {
    pub name: String,
    pub vendor: Vendor,
    pub vram_gb: Option<f64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub(crate) enum Vendor {
    #[serde(rename = "NVIDIA")]
    Nvidia,
    #[serde(rename = "AMD")]
    Amd,
    Intel,
    Apple,
    Other,
}

/// The maker, from a graphics card's name.
pub(crate) fn vendor(name: &str) -> Vendor {
    let lower = name.to_lowercase();
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    if has(&[
        "nvidia", "geforce", "rtx", "gtx", "quadro", "tesla", "titan",
    ]) {
        Vendor::Nvidia
    } else if has(&["amd", "radeon", "ati"]) {
        Vendor::Amd
    } else if has(&["intel", "arc", "iris", "uhd", "hd"]) {
        Vendor::Intel
    } else if has(&["apple"]) {
        Vendor::Apple
    } else {
        Vendor::Other
    }
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
/// Bytes in a kibibyte.
const KIB: f64 = 1024.0;
/// Video memory this close to a whole number of gigabytes is shown as that number.
const WHOLE_GB_TOLERANCE: f64 = 0.1;
/// Other video memory is shown to a tenth of a gigabyte.
const GB_TENTHS: f64 = 10.0;
/// The least video memory shown, in gigabytes.
const VRAM_MIN_GB: f64 = 0.1;
/// The most characters of a graphics card's model name kept from the PCI list.
const MODEL_MAX_CHARS: usize = 96;
/// Which dot-separated part of a Windows version is its build ("10.0.26100").
const BUILD_PART: usize = 2;

/// System memory in whole gigabytes.
pub(crate) fn ram_gb(bytes: f64) -> Option<f64> {
    (bytes.is_finite() && bytes > 0.0).then(|| (bytes / GIB).round().max(1.0))
}

/// Video memory: whole gigabytes when it is close to one (a 24 GB card says
/// 23.99), else to one decimal (small shared amounts).
pub(crate) fn vram_gb(bytes: f64) -> Option<f64> {
    if !bytes.is_finite() || bytes <= 0.0 {
        return None;
    }
    let size_gb = bytes / GIB;
    let whole = size_gb.round();
    if whole >= 1.0 && (size_gb - whole).abs() < WHOLE_GB_TOLERANCE {
        Some(whole)
    } else {
        Some(((size_gb * GB_TENTHS).round() / GB_TENTHS).max(VRAM_MIN_GB))
    }
}

/// Adapters that are not graphics cards: remote desktop, streaming and
/// virtual displays, and Windows' stand-in when no driver is installed.
fn not_a_card(name: &str) -> bool {
    let lower = name.to_lowercase();
    [
        "virtual",
        "indirect display",
        "remote display",
        "basic display",
        "basic render",
        "hyper-v",
        "mirror driver",
        "paravirtual",
    ]
    .iter()
    .any(|w| lower.contains(w))
}

/// The cards, matched with the video memory the drivers wrote down (by name).
fn cards(names: &[String], adapters: &[(String, f64)]) -> Vec<Gpu> {
    let key = |s: &str| s.trim().to_lowercase();
    let mut gpus: Vec<Gpu> = names
        .iter()
        .map(|n| n.trim())
        .filter(|n| !n.is_empty() && !not_a_card(n))
        .map(|name| {
            let bytes = adapters
                .iter()
                .find(|(desc, _)| key(desc) == key(name))
                .map(|a| a.1);
            Gpu {
                name: name.to_owned(),
                vendor: vendor(name),
                vram_gb: bytes.and_then(vram_gb),
            }
        })
        .collect();
    sort_main_first(&mut gpus);
    gpus
}

/// Graphics built into the processor, from the card's name: Intel's other than an Arc A or B
/// card, AMD's "Radeon Graphics" and "Vega N Graphics" chips. A name the launcher made up
/// ("AMD graphics card 0x73df") says nothing, so it counts as a card.
pub(crate) fn is_integrated(gpu: &Gpu) -> bool {
    let lower = gpu.name.to_lowercase();
    if lower.contains("graphics card 0x") {
        return false;
    }
    let words: Vec<&str> = lower
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let has = |list: &[&str]| words.iter().any(|w| list.contains(w));
    match gpu.vendor {
        Vendor::Intel => {
            // Arc A380, A770, B580: a card. "Arc Graphics" and "Arc 140V": the processor's.
            let model = words.iter().any(|word| {
                let bytes = word.as_bytes();
                bytes.len() == 4
                    && matches!(bytes[0], b'a' | b'b')
                    && bytes[1..].iter().all(u8::is_ascii_digit)
            });
            !(has(&["arc"]) && model)
        }
        Vendor::Amd => {
            let card = has(&[
                "rx", "pro", "vii", "fury", "nano", "instinct", "frontier", "firepro",
            ]) || (has(&["vega"]) && has(&["56", "64"]));
            !card && (has(&["graphics"]) || has(&["vega"]))
        }
        _ => false,
    }
}

fn vendor_rank(vendor: Vendor) -> u8 {
    match vendor {
        Vendor::Nvidia => 0,
        Vendor::Amd => 1,
        Vendor::Intel => 2,
        Vendor::Apple => 3,
        Vendor::Other => 4,
    }
}

/// The main card first, the one games use, by the one rule the launcher and the window share
/// (the community benchmark's too): a card before graphics built into the processor, then the
/// most video memory, then NVIDIA, AMD, Intel. On a Mac it is Apple's chip, the only one.
pub(crate) fn sort_main_first(gpus: &mut [Gpu]) {
    gpus.sort_by(main_order);
}

fn main_order(left: &Gpu, right: &Gpu) -> std::cmp::Ordering {
    is_integrated(left)
        .cmp(&is_integrated(right))
        .then(
            right
                .vram_gb
                .unwrap_or(0.0)
                .total_cmp(&left.vram_gb.unwrap_or(0.0)),
        )
        .then(vendor_rank(left.vendor).cmp(&vendor_rank(right.vendor)))
}

/// The main card (see [`sort_main_first`]).
pub(crate) fn main_gpu(gpus: &[Gpu]) -> Option<&Gpu> {
    gpus.iter().min_by(|a, b| main_order(a, b))
}

/// Looks at this PC (can take a few seconds; never panics, gives up after ~8 s).
pub(crate) fn detect() -> SystemInfo {
    let mut info = std::panic::catch_unwind(detect_inner).unwrap_or_default();
    // The window and every record take the first card as the main one.
    sort_main_first(&mut info.gpus);
    if let Some(charge) = crate::platform::commit_charge() {
        info.commit_limit_gb = Some(charge.limit_gb);
        info.commit_used_gb = Some(charge.used_gb);
    }
    // A driver that fails a query leaves it unknown; one that panics leaves all of it unknown.
    let mut graphics =
        std::panic::catch_unwind(crate::platform::graphics_features).unwrap_or_default();
    graphics.windows_build = cfg!(windows)
        .then(|| {
            info.os_build
                .or_else(|| windows_build(info.os_version.as_deref()?))
        })
        .flatten();
    info.graphics = Some(graphics);
    info
}

/// The build number from a Windows version ("10.0.26100" gives 26100).
pub(crate) fn windows_build(version: &str) -> Option<u32> {
    version
        .split('.')
        .nth(BUILD_PART)?
        .trim()
        .parse()
        .ok()
        .filter(|n| *n > 0)
}

#[cfg(windows)]
fn detect_inner() -> SystemInfo {
    windows::detect()
}

#[cfg(target_os = "macos")]
fn detect_inner() -> SystemInfo {
    macos::detect()
}

/// The share of unified memory a game can sensibly use: Apple's own
/// `recommendedMaxWorkingSetSize` is about three quarters, and the rest of
/// the system needs the remainder. Kept shy of it so a Fit warning is not
/// given to a build that fits.
#[cfg(target_os = "macos")]
const UNIFIED_SHARE: f64 = 0.7;

/// The graphics memory budget to report for a chip with unified memory.
#[cfg(target_os = "macos")]
fn unified_budget(ram_gb: Option<f64>) -> Option<f64> {
    /// Unified memory's budget goes in half-gigabyte steps: this many to a gigabyte.
    const BUDGET_STEPS_PER_GB: f64 = 2.0;
    let ram = ram_gb?;
    // Half-gigabyte steps, never less than one.
    Some(((ram * UNIFIED_SHARE * BUDGET_STEPS_PER_GB).round() / BUDGET_STEPS_PER_GB).max(1.0))
}

#[cfg(all(not(windows), not(target_os = "macos")))]
fn detect_inner() -> SystemInfo {
    let ram_gb = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| meminfo_bytes(&text))
        .and_then(ram_gb);
    let (cpu, cpu_cores) = std::fs::read_to_string("/proc/cpuinfo")
        .map(|text| parse_cpuinfo(&text))
        .unwrap_or((None, None));
    let gpus = linux_gpus(
        std::path::Path::new("/sys/bus/pci/devices"),
        pci_ids().as_deref(),
    );
    let read = |path: &str| {
        std::fs::read_to_string(path)
            .ok()
            .map(|text| text.trim().to_owned())
            .filter(|text| !text.is_empty())
    };
    // NVIDIA's driver says its version; the open drivers are the kernel's (`os_version`).
    let drivers: Vec<(String, String)> = read("/sys/module/nvidia/version")
        .map(|version| {
            gpus.iter()
                .filter(|gpu| gpu.vendor == Vendor::Nvidia)
                .map(|gpu| (gpu.name.clone(), version.clone()))
                .collect()
        })
        .unwrap_or_default();
    SystemInfo {
        gpus,
        ram_gb,
        cpu,
        cpu_cores,
        translated: false,
        commit_limit_gb: None,
        commit_used_gb: None,
        os_build: None,
        drivers,
        os_version: read("/proc/sys/kernel/osrelease"),
        graphics: None,
    }
}

/// The processor's name and its logical processor count, from /proc/cpuinfo.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn parse_cpuinfo(text: &str) -> (Option<String>, Option<u32>) {
    let name = text
        .lines()
        .find(|l| l.starts_with("model name"))
        .and_then(|l| l.split_once(':'))
        .map(|(_, value)| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let threads = text.lines().filter(|l| l.starts_with("processor")).count();
    (name, u32::try_from(threads).ok().filter(|n| *n > 0))
}

/// The graphics cards on the PCI bus (PCI class 03: display controllers), from sysfs.
/// The name is the maker and the device id; video memory is read where the driver
/// reports it (AMD's amdgpu does, NVIDIA's driver does not).
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn linux_gpus(bus: &std::path::Path, pci_ids: Option<&str>) -> Vec<Gpu> {
    let read = |path: std::path::PathBuf| std::fs::read_to_string(path).ok();
    let mut gpus: Vec<Gpu> = std::fs::read_dir(bus)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|entry| {
            let dir = entry.path();
            let class = read(dir.join("class"))?;
            if !class.trim().starts_with("0x03") {
                return None;
            }
            let vendor_id = read(dir.join("vendor"))?;
            let maker = match vendor_id.trim() {
                "0x10de" => "NVIDIA",
                "0x1002" => "AMD",
                "0x8086" => "Intel",
                _ => "Other",
            };
            let device = read(dir.join("device")).unwrap_or_default();
            // The model's name from the PCI id list when there is one, else the maker and the id.
            let name = pci_ids
                .and_then(|ids| pci_model(ids, vendor_id.trim(), device.trim()))
                .map(|model| match maker {
                    "Other" => model,
                    _ => format!("{maker} {model}"),
                })
                .unwrap_or_else(|| format!("{maker} graphics card {}", device.trim()));
            let vram_gb = read(dir.join("mem_info_vram_total"))
                .and_then(|bytes| bytes.trim().parse::<f64>().ok())
                .and_then(vram_gb);
            Some(Gpu {
                vendor: vendor(&name),
                name,
                vram_gb,
            })
        })
        .collect();
    sort_main_first(&mut gpus);
    gpus
}

/// A device's model from the PCI id list (`pci.ids`, as `lspci` reads it): the marketing name in
/// brackets when the list gives one ("AD104 [GeForce RTX 4070]" is "GeForce RTX 4070"), at most
/// 96 characters. Ids as sysfs writes them (`0x10de`, `0x2786`).
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn pci_model(ids: &str, vendor_id: &str, device_id: &str) -> Option<String> {
    let hex = |id: &str| id.trim().trim_start_matches("0x").to_ascii_lowercase();
    let (vendor_id, device_id) = (hex(vendor_id), hex(device_id));
    let mut in_vendor = false;
    for line in ids.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        if !line.starts_with('\t') {
            if in_vendor {
                return None;
            }
            in_vendor = line
                .split_whitespace()
                .next()
                .is_some_and(|id| id.eq_ignore_ascii_case(&vendor_id));
            continue;
        }
        if !in_vendor || line.starts_with("\t\t") {
            continue;
        }
        let (id, name) = line.trim().split_once(char::is_whitespace)?;
        if !id.eq_ignore_ascii_case(&device_id) {
            continue;
        }
        let name = name.trim();
        let model = match (name.find('['), name.rfind(']')) {
            (Some(open), Some(close)) if close > open + 1 => &name[open + 1..close],
            _ => name,
        };
        let model: String = model.trim().chars().take(MODEL_MAX_CHARS).collect();
        return (!model.is_empty()).then_some(model);
    }
    None
}

/// The PCI id list, where distributions keep it.
#[cfg(all(not(windows), not(target_os = "macos")))]
fn pci_ids() -> Option<String> {
    [
        "/usr/share/hwdata/pci.ids",
        "/usr/share/misc/pci.ids",
        "/usr/share/pci.ids",
    ]
    .iter()
    .find_map(|path| std::fs::read_to_string(path).ok())
}

/// `MemTotal` from /proc/meminfo, in bytes.
#[cfg_attr(any(windows, target_os = "macos"), allow(dead_code))]
fn meminfo_bytes(text: &str) -> Option<f64> {
    let line = text.lines().find(|l| l.starts_with("MemTotal:"))?;
    let kilobytes: f64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kilobytes * KIB)
}

/// What the PowerShell script prints, as JSON.
#[cfg_attr(not(windows), allow(dead_code))]
fn parse_report(json: &str) -> Option<SystemInfo> {
    let value: serde_json::Value =
        serde_json::from_str(json.trim().trim_start_matches('\u{feff}')).ok()?;
    // PowerShell writes a list of one as the item itself, and none as null.
    let list = |value: &serde_json::Value| -> Vec<serde_json::Value> {
        match value {
            serde_json::Value::Array(items) => items.clone(),
            serde_json::Value::Null => Vec::new(),
            other => vec![other.clone()],
        }
    };
    let number = |value: &serde_json::Value| {
        value
            .as_f64()
            .or_else(|| value.as_str().and_then(|s| s.trim().parse().ok()))
    };
    let names: Vec<String> = list(&value["gpus"])
        .iter()
        .filter_map(|n| n.as_str().map(str::to_owned))
        .collect();
    let adapters: Vec<(String, f64)> = list(&value["adapters"])
        .iter()
        .filter_map(|a| Some((a["desc"].as_str()?.to_owned(), number(&a["bytes"])?)))
        .collect();
    // The memory modules' total, else what Windows can use (a little less).
    let ram = number(&value["installed"])
        .filter(|b| *b > 0.0)
        .or_else(|| number(&value["ram"]));
    let cpu = value["cpu"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned);
    let cpu_cores = number(&value["cpu_cores"])
        .filter(|n| *n >= 1.0)
        .map(|n| n.round() as u32);
    Some(SystemInfo {
        gpus: cards(&names, &adapters),
        ram_gb: ram.and_then(ram_gb),
        cpu,
        cpu_cores,
        translated: false,
        commit_limit_gb: None,
        commit_used_gb: None,
        os_build: number(&value["build"])
            .map(|n| n.round() as u32)
            .filter(|n| *n > 0),
        drivers: list(&value["drivers"])
            .iter()
            .filter_map(|driver| {
                let name = driver["name"].as_str()?.trim();
                let version = driver["version"].as_str()?.trim();
                (!name.is_empty() && !version.is_empty())
                    .then(|| (name.to_owned(), version.to_owned()))
            })
            .collect(),
        os_version: value["version"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned),
        graphics: None,
    })
}

#[cfg(windows)]
pub(crate) mod windows {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// The graphics cards, the video memory each driver wrote in the registry
    /// (`AdapterRAM` stops at 4 GB, `qwMemorySize` does not) and the memory.
    const SCRIPT: &str = r#"
$ErrorActionPreference = 'SilentlyContinue'
function Bytes($v) {
  if ($v -is [byte[]]) {
    if ($v.Length -ge 8) { return [double][BitConverter]::ToUInt64($v, 0) }
    if ($v.Length -ge 4) { return [double][BitConverter]::ToUInt32($v, 0) }
    return $null
  }
  if ($null -ne $v) { return [double]$v }
  return $null
}
$adapters = @()
foreach ($key in @(Get-ItemProperty 'HKLM:\SYSTEM\ControlSet001\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}\0*')) {
  $b = Bytes $key.'HardwareInformation.qwMemorySize'
  if ($null -eq $b) { $b = Bytes $key.'HardwareInformation.MemorySize' }
  if ($key.DriverDesc -and $b) { $adapters += [pscustomobject]@{ desc = [string]$key.DriverDesc; bytes = $b } }
}
$gpus = @(Get-CimInstance Win32_VideoController | ForEach-Object { [string]$_.Name })
$ram = [double](Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory
$installed = [double]((Get-CimInstance Win32_PhysicalMemory | Measure-Object -Property Capacity -Sum).Sum)
$cpuName = [string](Get-CimInstance Win32_Processor | Select-Object -First 1 -ExpandProperty Name)
$cores = [int]((Get-CimInstance Win32_Processor | Measure-Object -Property NumberOfLogicalProcessors -Sum).Sum)
$os = Get-CimInstance Win32_OperatingSystem
$build = [string]$os.BuildNumber
$drivers = @(Get-CimInstance Win32_VideoController | ForEach-Object { [pscustomobject]@{ name = [string]$_.Name; version = [string]$_.DriverVersion } })
[pscustomobject]@{ gpus = $gpus; adapters = $adapters; ram = $ram; installed = $installed; cpu = $cpuName; cpu_cores = $cores; build = $build; version = [string]$os.Version; drivers = $drivers } | ConvertTo-Json -Compress -Depth 4
"#;

    const TIMEOUT: Duration = Duration::from_secs(8);
    /// How often the report's process is looked at while it runs.
    const POLL: Duration = Duration::from_millis(50);

    pub(super) fn detect() -> SystemInfo {
        run().and_then(|out| parse_report(&out)).unwrap_or_default()
    }

    pub(crate) fn powershell() -> std::path::PathBuf {
        let root = std::env::var_os("SystemRoot")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| "C:\\Windows".into());
        let full = root
            .join("System32")
            .join("WindowsPowerShell")
            .join("v1.0")
            .join("powershell.exe");
        if full.is_file() {
            full
        } else {
            "powershell.exe".into()
        }
    }

    fn run() -> Option<String> {
        let utf16: Vec<u8> = SCRIPT.encode_utf16().flat_map(u16::to_le_bytes).collect();
        let encoded = base64(&utf16);
        let mut command = Command::new(powershell());
        command
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-EncodedCommand",
                encoded.as_str(),
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        crate::platform::hide_window(&mut command);
        let mut child = command.spawn().ok()?;
        let mut stdout = child.stdout.take()?;
        let reader = std::thread::spawn(move || {
            let mut out = String::new();
            let _ = stdout.read_to_string(&mut out);
            out
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < TIMEOUT => std::thread::sleep(POLL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return None;
                }
            }
        }
        reader.join().ok()
    }

    pub(crate) fn base64(bytes: &[u8]) -> String {
        const ABC: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
        /// Base64 turns each group of this many bytes into [`GROUP_CHARS`] characters.
        const GROUP_BYTES: usize = 3;
        /// The characters of one group.
        const GROUP_CHARS: usize = 4;
        /// The bits one character holds.
        const CHAR_BITS: usize = 6;
        /// The bits of one character.
        const CHAR_MASK: u32 = (1 << CHAR_BITS) - 1;
        let mut out = String::with_capacity(bytes.len().div_ceil(GROUP_BYTES) * GROUP_CHARS);
        for chunk in bytes.chunks(GROUP_BYTES) {
            let byte = |at: usize| *chunk.get(at).unwrap_or(&0);
            let group = u32::from_be_bytes([0, byte(0), byte(1), byte(2)]);
            for i in 0..GROUP_CHARS {
                if i <= chunk.len() {
                    let shift = (GROUP_CHARS - 1 - i) * CHAR_BITS;
                    out.push(ABC[(group >> shift & CHAR_MASK) as usize] as char);
                } else {
                    out.push('=');
                }
            }
        }
        out
    }

    #[test]
    fn base64_matches_the_standard_alphabet() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }
}

#[cfg(target_os = "macos")]
mod macos {
    use super::*;
    use std::io::Read;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    /// The longest `system_profiler` may take.
    const PROFILER_TIMEOUT: Duration = Duration::from_secs(3);
    /// How often `system_profiler` is looked at while it runs.
    const PROFILER_POLL: Duration = Duration::from_millis(50);

    /// One `sysctl` value, trimmed; `None` when the key is unknown.
    fn sysctl(key: &str) -> Option<String> {
        let out = Command::new("/usr/sbin/sysctl")
            .args(["-n", key])
            .stdin(Stdio::null())
            .stderr(Stdio::null())
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|value| !value.is_empty())
    }

    /// A "4 GB" / "1536 MB" memory figure in bytes.
    fn bytes_from_text(text: &str) -> Option<f64> {
        let number: f64 = text
            .split_whitespace()
            .find(|word| word.chars().next().is_some_and(|c| c.is_ascii_digit()))?
            .trim_end_matches(|c: char| !c.is_ascii_digit())
            .parse()
            .ok()?;
        let unit = text.to_lowercase();
        let factor = if unit.contains("gb") {
            GIB
        } else if unit.contains("mb") {
            GIB / KIB
        } else {
            return None;
        };
        Some(number * factor)
    }

    /// The displays `system_profiler` reports: (name, video memory when given).
    fn parse_displays(json: &str) -> Vec<(String, Option<f64>)> {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(json) else {
            return Vec::new();
        };
        let list = value["SPDisplaysDataType"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        list.iter()
            .filter_map(|entry| {
                let name = entry["sppci_model"]
                    .as_str()
                    .or_else(|| entry["_name"].as_str())?
                    .trim()
                    .to_owned();
                if name.is_empty() {
                    return None;
                }
                let memory = [
                    "spdisplays_vram",
                    "spdisplays_vram_shared",
                    "_spdisplays_vram",
                ]
                .iter()
                .find_map(|key| entry[*key].as_str().and_then(bytes_from_text));
                Some((name, memory))
            })
            .collect()
    }

    /// The graphics cards `system_profiler` lists (a couple of seconds; gives
    /// up after three so a wedged profiler never holds the start).
    fn displays() -> Vec<(String, Option<f64>)> {
        let mut command = Command::new("/usr/sbin/system_profiler");
        command
            .args(["SPDisplaysDataType", "-json"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let Ok(mut child) = command.spawn() else {
            return Vec::new();
        };
        let mut stdout = child.stdout.take().expect("piped");
        let reader = std::thread::spawn(move || {
            let mut out = String::new();
            let _ = stdout.read_to_string(&mut out);
            out
        });
        let start = Instant::now();
        loop {
            match child.try_wait() {
                Ok(Some(_)) => break,
                Ok(None) if start.elapsed() < PROFILER_TIMEOUT => std::thread::sleep(PROFILER_POLL),
                _ => {
                    let _ = child.kill();
                    let _ = child.wait();
                    return Vec::new();
                }
            }
        }
        reader
            .join()
            .ok()
            .map(|out| parse_displays(&out))
            .unwrap_or_default()
    }

    pub(super) fn detect() -> SystemInfo {
        let cpu = sysctl("machdep.cpu.brand_string");
        let ram = sysctl("hw.memsize")
            .and_then(|value| value.parse::<f64>().ok())
            .and_then(ram_gb);
        let translated = sysctl("sysctl.proc_translated").as_deref() == Some("1");
        let cpu_cores = sysctl("hw.logicalcpu")
            .or_else(|| sysctl("hw.ncpu"))
            .and_then(|value| value.parse::<u32>().ok())
            .filter(|n| *n >= 1);
        // A whole-chip Apple GPU shares the system's memory; a discrete or
        // Intel Mac card has its own and is read from `system_profiler`.
        let gpus = match cpu.clone().filter(|chip| chip.starts_with("Apple")) {
            Some(chip) => vec![Gpu {
                name: format!("{chip} (Unified Memory)"),
                vendor: Vendor::Apple,
                vram_gb: unified_budget(ram),
            }],
            None => {
                let found: Vec<Gpu> = displays()
                    .into_iter()
                    .filter(|(name, _)| !not_a_card(name))
                    .map(|(name, bytes)| Gpu {
                        vendor: vendor(&name),
                        name,
                        vram_gb: bytes.and_then(vram_gb),
                    })
                    .collect();
                // No answer (killed, or a profiler that failed): name the
                // machine's chip so the fit check still has something to go on.
                if found.is_empty() {
                    chip_gpu(&sysctl("hw.model")).into_iter().collect()
                } else {
                    found
                }
            }
        };
        SystemInfo {
            gpus,
            ram_gb: ram,
            cpu,
            cpu_cores,
            translated,
            commit_limit_gb: None,
            commit_used_gb: None,
            os_build: None,
            drivers: Vec::new(),
            os_version: sysctl("kern.osproductversion"),
            graphics: None,
        }
    }

    /// The card a fallback can name when `system_profiler` gave nothing: an
    /// Intel Mac's integrated-graphics family from the model identifier.
    fn chip_gpu(model: &Option<String>) -> Option<Gpu> {
        let model = model.as_ref()?;
        let name = if model.starts_with("MacBookPro1") || model.starts_with("MacBookAir1") {
            "Intel integrated graphics"
        } else if model.starts_with("MacPro") || model.starts_with("iMac") {
            "Graphics"
        } else {
            "Unknown graphics"
        };
        Some(Gpu {
            name: name.to_owned(),
            vendor: Vendor::Other,
            vram_gb: None,
        })
    }

    #[test]
    fn displays_are_read_from_the_profiler_report() {
        let report = r#"{"SPDisplaysDataType":[{"sppci_model":"Apple M3 Pro","spdisplays_vram_shared":"18 GB"},
            {"_name":"Apple Paravirtual device","spdisplays_vram":"0 MB"},
            {"sppci_model":"AMD Radeon Pro 5500M","spdisplays_vram":"4 GB"}]}"#;
        let found = parse_displays(report);
        assert_eq!(found.len(), 3);
        assert_eq!(found[0].0, "Apple M3 Pro");
        assert_eq!(found[0].1, Some(18.0 * GIB));
        assert_eq!(found[2].1, Some(4.0 * GIB));
        assert!(parse_displays("not json").is_empty());
        assert!(parse_displays("{}").is_empty());
    }

    #[test]
    fn a_missing_profiler_answer_still_names_the_graphics() {
        let Some(gpu) = chip_gpu(&Some("MacBookPro16,1".to_string())) else {
            panic!("a model identifier names a card")
        };
        assert_eq!(gpu.name, "Intel integrated graphics");
        assert!(chip_gpu(&None).is_none());
    }

    #[test]
    fn the_unified_budget_is_a_share_of_memory_in_half_gigabyte_steps() {
        assert_eq!(unified_budget(Some(16.0)), Some(11.0)); // 11.2, shy of Apple's 75%
        assert_eq!(unified_budget(Some(8.0)), Some(5.5));
        assert_eq!(unified_budget(Some(64.0)), Some(45.0));
        assert_eq!(unified_budget(None), None);
        assert!(unified_budget(Some(1.0)).unwrap() >= 1.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vendors_come_from_the_card_name() {
        for (name, want) in [
            ("NVIDIA GeForce RTX 4090", Vendor::Nvidia),
            ("NVIDIA RTX A4000", Vendor::Nvidia),
            ("GeForce GTX 1080 Ti", Vendor::Nvidia),
            ("Quadro P2000", Vendor::Nvidia),
            ("AMD Radeon RX 7900 XTX", Vendor::Amd),
            ("Radeon(TM) Graphics", Vendor::Amd),
            ("AMD Radeon(TM) 780M", Vendor::Amd),
            ("Intel(R) Arc(TM) A770 Graphics", Vendor::Intel),
            ("Intel(R) UHD Graphics 630", Vendor::Intel),
            ("Intel(R) Iris(R) Xe Graphics", Vendor::Intel),
            ("Apple M2 Pro", Vendor::Apple),
            ("Moore Threads MTT S80", Vendor::Other),
            ("Research Graphics", Vendor::Other),
        ] {
            assert_eq!(vendor(name), want, "{name}");
        }
    }

    #[test]
    fn gigabytes_are_rounded_for_people() {
        assert_eq!(ram_gb(34_225_520_640.0), Some(32.0)); // 31.87 GiB usable of 32
        assert_eq!(ram_gb(17_179_869_184.0), Some(16.0));
        assert_eq!(ram_gb(0.0), None);
        assert_eq!(ram_gb(f64::NAN), None);
        assert_eq!(vram_gb(25_757_220_864.0), Some(24.0)); // RTX 4090
        assert_eq!(vram_gb(12_884_901_888.0), Some(12.0));
        assert_eq!(vram_gb(8_573_157_376.0), Some(8.0)); // 7.98 GiB
        assert_eq!(vram_gb(536_870_912.0), Some(0.5));
        assert_eq!(vram_gb(134_217_728.0), Some(0.1));
        assert_eq!(vram_gb(-1.0), None);
    }

    #[test]
    fn the_powershell_report_is_read_with_its_quirks() {
        let report = r#"{"gpus":["NVIDIA GeForce RTX 4070","Intel(R) UHD Graphics 770","Parsec Virtual Display Adapter"],
            "adapters":[{"desc":"Intel(R) UHD Graphics 770","bytes":134217728},{"desc":"NVIDIA GeForce RTX 4070","bytes":12884901888}],
            "ram":34225520640,"installed":34359738368,
            "cpu":"  AMD Ryzen 7 5800X 8-Core Processor  ","cpu_cores":16,
            "version":"10.0.26100","drivers":[{"name":"NVIDIA GeForce RTX 4070","version":"32.0.15.6094"},{"name":"Intel(R) UHD Graphics 770","version":""}]}"#;
        let info = parse_report(report).unwrap();
        assert_eq!(info.os_version.as_deref(), Some("10.0.26100"));
        assert_eq!(
            info.driver_of("NVIDIA GeForce RTX 4070").as_deref(),
            Some("32.0.15.6094")
        );
        assert_eq!(info.driver_of("Intel(R) UHD Graphics 770"), None);
        assert_eq!(info.ram_gb, Some(32.0));
        assert_eq!(
            info.cpu.as_deref(),
            Some("AMD Ryzen 7 5800X 8-Core Processor")
        );
        assert_eq!(info.cpu_cores, Some(16));
        assert_eq!(info.gpus.len(), 2);
        assert_eq!(
            info.gpus[0],
            Gpu {
                name: "NVIDIA GeForce RTX 4070".into(),
                vendor: Vendor::Nvidia,
                vram_gb: Some(12.0)
            }
        );
        assert_eq!(info.gpus[1].vendor, Vendor::Intel);
        // One card comes as the item itself; no registry match leaves the memory unknown.
        let one = parse_report("\u{feff}{\"gpus\":\"AMD Radeon RX 6600\",\"adapters\":null,\"ram\":17179869184,\"installed\":0,\"cpu\":\"\",\"cpu_cores\":0}").unwrap();
        assert_eq!(
            one.gpus,
            vec![Gpu {
                name: "AMD Radeon RX 6600".into(),
                vendor: Vendor::Amd,
                vram_gb: None
            }]
        );
        assert_eq!(one.ram_gb, Some(16.0));
        // An empty processor name and a zero core count are no answer at all.
        assert_eq!((one.cpu, one.cpu_cores), (None, None));
        assert!(parse_report("not json").is_none());
    }

    #[test]
    fn linux_processor_and_threads_are_read_from_cpuinfo() {
        let text = "processor\t: 0\nvendor_id\t: AuthenticAMD\nmodel name\t: AMD Ryzen 7 5800X 8-Core Processor\n\nprocessor\t: 1\nmodel name\t: AMD Ryzen 7 5800X 8-Core Processor\n";
        let (name, threads) = parse_cpuinfo(text);
        assert_eq!(name.as_deref(), Some("AMD Ryzen 7 5800X 8-Core Processor"));
        assert_eq!(threads, Some(2));
        assert_eq!(parse_cpuinfo(""), (None, None));
    }

    #[test]
    fn linux_graphics_cards_come_from_the_pci_display_class() {
        let root = std::env::temp_dir().join(format!("vl-pci-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let card = |name: &str, class: &str, vendor: &str, vram: Option<&str>| {
            let dir = root.join(name);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join("class"), class).unwrap();
            std::fs::write(dir.join("vendor"), vendor).unwrap();
            std::fs::write(dir.join("device"), "0x2504\n").unwrap();
            if let Some(vram) = vram {
                std::fs::write(dir.join("mem_info_vram_total"), vram).unwrap();
            }
        };
        card("0000-01-00.0", "0x030000\n", "0x10de\n", None);
        card(
            "0000-06-00.0",
            "0x030000\n",
            "0x1002\n",
            Some("17179869184\n"),
        );
        card("0000-00-1f.3", "0x040300\n", "0x8086\n", None);
        let gpus = linux_gpus(&root, None);
        assert_eq!(gpus.len(), 2, "the audio device is not a card");
        assert_eq!(gpus[0].vendor, Vendor::Amd);
        assert_eq!(gpus[0].vram_gb, Some(16.0));
        assert_eq!(gpus[1].vendor, Vendor::Nvidia);
        assert_eq!(gpus[1].vram_gb, None);
        assert_eq!(gpus[1].name, "NVIDIA graphics card 0x2504");
        // With the PCI id list, the model's own name.
        let ids = "# comment\n10de  NVIDIA Corporation\n\t2504  GA106 [GeForce RTX 3060 Lite Hash Rate]\n\t\t1458 4074  subsystem\n1002  Advanced Micro Devices, Inc. [AMD/ATI]\n\t2504  Made up\n";
        let named = linux_gpus(&root, Some(ids));
        assert_eq!(named[1].name, "NVIDIA GeForce RTX 3060 Lite Hash Rate");
        assert_eq!(named[1].vendor, Vendor::Nvidia);
        assert_eq!(named[0].name, "AMD Made up");
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn pci_models_come_from_the_id_list() {
        let ids = "10de  NVIDIA Corporation\n\t2786  AD104 [GeForce RTX 4070]\n\t1234  No brackets\n8086  Intel Corporation\n\t46a6  Alder Lake-P GT2 [Iris Xe Graphics]\n\t2786  Not NVIDIA\n";
        assert_eq!(
            pci_model(ids, "0x10de", "0x2786").as_deref(),
            Some("GeForce RTX 4070")
        );
        assert_eq!(
            pci_model(ids, "0x10DE", "0x1234").as_deref(),
            Some("No brackets")
        );
        assert_eq!(
            pci_model(ids, "0x8086", "0x46a6").as_deref(),
            Some("Iris Xe Graphics")
        );
        assert_eq!(
            pci_model(ids, "0x8086", "0x2786").as_deref(),
            Some("Not NVIDIA")
        );
        assert_eq!(pci_model(ids, "0x10de", "0x9999"), None);
        assert_eq!(pci_model(ids, "0x1002", "0x2786"), None);
    }

    fn gpu(name: &str, vram: Option<f64>) -> Gpu {
        Gpu {
            name: name.into(),
            vendor: vendor(name),
            vram_gb: vram,
        }
    }

    #[test]
    fn integrated_graphics_are_told_from_cards() {
        for name in [
            "Intel(R) UHD Graphics 770",
            "Intel(R) Iris(R) Xe Graphics",
            "Intel(R) Arc(TM) Graphics",
            "Intel(R) Arc(TM) 140V GPU (16GB)",
            "AMD Radeon(TM) Graphics",
            "AMD Radeon 780M Graphics",
            "AMD Radeon(TM) Vega 8 Graphics",
        ] {
            assert!(is_integrated(&gpu(name, None)), "{name}");
        }
        for name in [
            "Intel(R) Arc(TM) A770 Graphics",
            "Intel(R) Arc(TM) B580 Graphics",
            "AMD Radeon RX 6700 XT",
            "AMD Radeon RX 7900M",
            "AMD Radeon Pro W6800",
            "Radeon RX Vega 64",
            "NVIDIA GeForce RTX 4070",
            "AMD graphics card 0x73df",
            "Intel graphics card 0x56a0",
            "Apple M2 Pro (Unified Memory)",
        ] {
            assert!(!is_integrated(&gpu(name, None)), "{name}");
        }
    }

    #[test]
    fn the_main_gpu_is_the_card_with_the_most_video_memory() {
        let main = |list: &[Gpu]| main_gpu(list).map(|g| g.name.clone());
        // A card before integrated graphics, even one with more (shared) memory.
        let laptop = [
            gpu("AMD Radeon(TM) Graphics", Some(16.0)),
            gpu("NVIDIA GeForce RTX 4060 Laptop GPU", Some(8.0)),
        ];
        assert_eq!(
            main(&laptop).as_deref(),
            Some("NVIDIA GeForce RTX 4060 Laptop GPU")
        );
        // The most video memory wins between cards, whoever makes them.
        let two = [
            gpu("NVIDIA GeForce RTX 3060", Some(12.0)),
            gpu("AMD Radeon RX 7900 XTX", Some(24.0)),
        ];
        assert_eq!(main(&two).as_deref(), Some("AMD Radeon RX 7900 XTX"));
        // A tie: NVIDIA, then AMD, then Intel.
        let tie = [
            gpu("Intel(R) Arc(TM) A770 Graphics", Some(16.0)),
            gpu("AMD Radeon RX 7800 XT", Some(16.0)),
            gpu("NVIDIA GeForce RTX 4060 Ti", Some(16.0)),
        ];
        assert_eq!(main(&tie).as_deref(), Some("NVIDIA GeForce RTX 4060 Ti"));
        let tie = [tie[0].clone(), tie[1].clone()];
        assert_eq!(main(&tie).as_deref(), Some("AMD Radeon RX 7800 XT"));
        // Unknown memory counts as none; only integrated graphics: the bigger one.
        let unknown = [
            gpu("NVIDIA graphics card 0x2786", None),
            gpu("AMD graphics card 0x73df", Some(12.0)),
        ];
        assert_eq!(main(&unknown).as_deref(), Some("AMD graphics card 0x73df"));
        let igpus = [
            gpu("Intel(R) UHD Graphics 630", Some(1.0)),
            gpu("AMD Radeon(TM) Graphics", Some(2.0)),
        ];
        assert_eq!(main(&igpus).as_deref(), Some("AMD Radeon(TM) Graphics"));
        assert_eq!(main(&[]), None);
        // Sorting puts it first, as the window takes it.
        let mut sorted = laptop.to_vec();
        sort_main_first(&mut sorted);
        assert_eq!(sorted[0].name, "NVIDIA GeForce RTX 4060 Laptop GPU");
        let apple = [gpu("Apple M3 (Unified Memory)", Some(11.0))];
        assert_eq!(main(&apple).as_deref(), Some("Apple M3 (Unified Memory)"));
    }

    #[test]
    fn meminfo_total_is_read() {
        assert_eq!(
            meminfo_bytes("MemTotal:       16303428 kB\nMemFree: 1 kB\n"),
            Some(16_694_710_272.0)
        );
        assert_eq!(meminfo_bytes("nothing"), None);
    }

    #[test]
    fn serializes_as_the_window_expects() {
        let info = SystemInfo {
            gpus: vec![Gpu {
                name: "X".into(),
                vendor: Vendor::Nvidia,
                vram_gb: None,
            }],
            ram_gb: Some(16.0),
            cpu: Some("Y".into()),
            cpu_cores: Some(8),
            translated: false,
            commit_limit_gb: None,
            commit_used_gb: None,
            os_build: None,
            drivers: Vec::new(),
            os_version: None,
            graphics: Some(crate::platform::GraphicsFeatures {
                mesh_shaders: Some(true),
                upload_heaps: None,
                shader_model: Some("6.6".into()),
                windows_build: Some(22631),
            }),
        };
        assert_eq!(
            serde_json::to_string(&info).unwrap(),
            r#"{"gpus":[{"name":"X","vendor":"NVIDIA","vram_gb":null}],"ram_gb":16.0,"cpu":"Y","cpu_cores":8,"translated":false,"commit_limit_gb":null,"commit_used_gb":null,"os_version":null,"graphics":{"mesh_shaders":true,"upload_heaps":null,"shader_model":"6.6","windows_build":22631}}"#
        );
    }

    #[test]
    fn reads_the_windows_build_from_its_version() {
        assert_eq!(windows_build("10.0.26100"), Some(26100));
        assert_eq!(windows_build("10.0.22631.4460"), Some(22631));
        assert_eq!(windows_build("10.0"), None);
        assert_eq!(windows_build("10.0.x"), None);
    }

    #[test]
    fn graphics_features_never_panic_and_are_unknown_off_windows() {
        let features = crate::platform::graphics_features();
        if !cfg!(windows) {
            assert_eq!(features, crate::platform::GraphicsFeatures::default());
        }
    }

    #[test]
    fn a_peak_commit_needs_its_margin_under_the_commit_limit() {
        // 54 GB limit, 40 GB peak: 44 GB is what a peak needs, so it fits.
        assert!(!commit_short(54.0, 40.0));
        // Exactly the peak plus the margin is enough; a tenth of a GB less is not.
        assert!(!commit_short(40.0 + COMMIT_MARGIN_GB, 40.0));
        assert!(commit_short(40.0 + COMMIT_MARGIN_GB - 0.1, 40.0));
        // A 32 GB machine with a 34 GB page-file-backed limit cannot take a 40 GB peak.
        assert!(commit_short(34.0, 40.0));
    }

    #[test]
    fn commit_pages_become_gigabytes_to_one_decimal() {
        use crate::platform::commit_from_pages;
        // 4 KiB pages: 54 GiB of limit is 14155776 pages; 10 GiB in use is 2621440 pages.
        let charge = commit_from_pages(14_155_776, 2_621_440, 4096).unwrap();
        assert_eq!(charge.limit_gb, 54.0);
        assert_eq!(charge.used_gb, 10.0);
        assert_eq!(
            commit_from_pages(0, 10, 4096),
            None,
            "an empty limit is no answer"
        );
        assert_eq!(commit_from_pages(10, 10, 0), None, "a page size is needed");
    }
}
