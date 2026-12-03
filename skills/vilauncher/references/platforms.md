# Platforms: runtime and debugging

Start with `deps [<repo>]` on any system: it lists the runtime parts (found, missing, not
installed) and, for a build, the libraries its program links.

## Windows

Runtime:

| Part | If missing |
| --- | --- |
| Direct3D 12, DXGI | Update Windows and the GPU driver |
| Visual C++ runtime (`vcruntime140.dll`) | `winget install Microsoft.VCRedist.2015+.x64` |
| Vulkan loader (optional) | Comes with the GPU driver |

Logs: VIctory writes `%LOCALAPPDATA%\victory\logs\play-*.log`. Crashes: `<data>\<titleid>\crashes.log`.

Crash dumps:

- **WER LocalDumps** (admin, once): key
  `HKLM\SOFTWARE\Microsoft\Windows\Windows Error Reporting\LocalDumps\victory.exe` with
  `DumpFolder` (REG_EXPAND_SZ), `DumpType` = 2 (full), `DumpCount` (REG_DWORD). Every crash
  then leaves a dump. Ask the player before you change the registry.
- **ProcDump**: `procdump -e -ma -x <dumpdir> victory.exe` (start and dump on an unhandled
  exception), `procdump -ma <pid>` (dump a running or hung process).
- **cdb / WinDbg**: `cdb -z <file>.dmp -c "!analyze -v; q"`. Set `_NT_SYMBOL_PATH` to the
  build's `.pdb` folder plus `srv*<cache>*https://msdl.microsoft.com/download/symbols`.
- **rust-minidump**: `minidump-stackwalk <file>.dmp <symbols-dir>` on any system.

GPU: PIX (D3D12 captures, timing, debug layer messages), Nsight Graphics and Nsight Systems
(NVIDIA; device-removed data), RenderDoc. `DXGI_ERROR_DEVICE_REMOVED` / `DEVICE_HUNG`: get the
D3D12 debug layer output (diagnostics builds turn it on) and the removal reason.

Console runs: `.ps1` scripts, `powershell -ExecutionPolicy Bypass -File <file>.ps1`.

## macOS

Windows builds run through a runner: CrossOver, or Wine / Game Porting Toolkit, with
D3DMetal for D3D12 and MoltenVK for Vulkan. On Apple silicon they need Rosetta 2.

| Part | If missing |
| --- | --- |
| Rosetta 2 | `softwareupdate --install-rosetta --agree-to-license` |
| CrossOver or Wine / GPTK | Install one; pick it in Settings › Game and tools |
| CrossOver bottle | Create one in CrossOver |
| D3DMetal | Update CrossOver or GPTK |
| MoltenVK | `brew install molten-vk` or CrossOver's own |

Debugging:

- Console runs are `.command` files: double-click (Terminal opens) or `bash <file>.command`.
  The program is the runner's `wine` with the Windows program as an argument; `err:` and
  `fixme:` lines are Wine's. Add `WINEDEBUG=+loaddll,+seh` to the script for DLL loading and
  exceptions.
- Native crashes: `~/Library/Logs/DiagnosticReports/*.ips` (JSON), also in Console.app.
- Libraries: `otool -L <program>`; `dyld: Library not loaded` names the missing one.
- Metal: `MTL_DEBUG_LAYER=1`, `MTL_SHADER_VALIDATION=1`. MoltenVK: `MVK_CONFIG_LOG_LEVEL=3`.
- `lldb -- <program>`; Instruments (Time Profiler, Metal System Trace).
- Gatekeeper, signing and the runner: `docs/MACOS.md` in the VILauncher repository.

## Linux

The launcher runs native Linux builds only, never Windows programs through Wine or Proton.

| Part | If missing |
| --- | --- |
| Vulkan loader and driver | Debian/Ubuntu `sudo apt install libvulkan1 mesa-vulkan-drivers vulkan-tools`; Fedora `sudo dnf install vulkan-loader mesa-vulkan-drivers vulkan-tools`; Arch `sudo pacman -S vulkan-icd-loader vulkan-tools` plus the driver. NVIDIA's driver has its own ICD. |
| WebKitGTK 4.1 (the launcher) | `libwebkit2gtk-4.1-0`, `webkit2gtk4.1` or `webkit2gtk-4.1`; bundled in the AppImage |
| glibc | Must be at least as new as the build's |

Debugging:

- Console runs are `.sh` files: `bash <file>.sh`, then `tail -f` the log.
- `ldd <program>`: `not found` lines are missing libraries.
- `vulkaninfo --summary`: which GPUs Vulkan sees. `VK_LOADER_DEBUG=all` shows the loader's search.
- Validation: `VK_LOADER_LAYERS_ENABLE=*validation` (package `vulkan-validationlayers`).
- Crashes: `coredumpctl list`, `coredumpctl info <pid>`, `coredumpctl gdb <pid>`, then `bt full`.
- Performance: `mangohud <program>`; RenderDoc for frames; Tracy if the build has zones.
- DXVK (Wine or Proton outside the launcher): `DXVK_HUD=full`, `DXVK_LOG_PATH=<dir>`.

## Everywhere

- `RUST_BACKTRACE=full` (Verbose builds sets it), `RUST_LOG=debug`.
- `RUSTC_WRAPPER=sccache` for faster rebuilds of large forks.
- Reverse engineering of code without source: REA (MCP server, npm `rea-agents`) with Ghidra.
  Only for programs the player may analyse.
