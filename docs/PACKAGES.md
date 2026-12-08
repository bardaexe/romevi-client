# Package managers

Every release (a `v*` tag) builds these files and publishes them on the release page:

| File | For |
| --- | --- |
| `VILauncher.exe`, `VILauncher_<version>_x64-setup.exe` | Windows (portable, installer) |
| `VILauncher_<version>_universal.dmg` | macOS |
| `VILauncher_<version>_amd64.AppImage` | any 64-bit Linux |
| `VILauncher_<version>_amd64.deb` | Debian, Ubuntu, Mint, Pop!_OS |
| `VILauncher-<version>-1.x86_64.rpm` | Fedora |

The **Update the package managers** job in `.github/workflows/build.yml` then runs
`scripts/package-manifests.mjs` on the release's `latest.json` and commits the result to
`main` (`[skip ci]`). Do not edit these files by hand; change the script.

| Channel | File | Install | Needs |
| --- | --- | --- | --- |
| Scoop | `bucket/vilauncher.json` | `scoop bucket add vilauncher https://github.com/dazacode/vilauncher` then `scoop install vilauncher/vilauncher` | nothing: this repo is the bucket |
| Homebrew | `Casks/vilauncher.rb` | `brew tap dazacode/vilauncher https://github.com/dazacode/vilauncher` then `brew install --cask dazacode/vilauncher/vilauncher` | nothing: this repo is the tap |
| AUR | not here: [`vilauncher`](https://aur.archlinux.org/packages/vilauncher), kept by Felitendo, builds from the release's source and updates itself (github.com/Felitendo/PKGBUILDS) | `yay -S vilauncher` | nothing from us |
| winget | in microsoft/winget-pkgs (`dazacode.VILauncher`) | `winget install dazacode.VILauncher` | the first version merged there, and the `WINGET_TOKEN` secret |

`vilauncher-bin` on the AUR is a different program (a Minecraft launcher); do not point players to it.

## Setting up winget

1. Submit the first version once, e.g. with
   `komac new dazacode.VILauncher --version <version> --urls <setup.exe URL> --submit`
   or `wingetcreate new <setup.exe URL>`, and wait for Microsoft's review to merge it.
2. Put a classic GitHub token with `public_repo` in the repository secret `WINGET_TOKEN`.
   Each release then opens the update PR in microsoft/winget-pkgs.

## Updating

The launcher replaces itself on Windows and macOS, so Scoop and Homebrew may list an older
version than the one running; `scoop update` / `brew upgrade` catch up. On Linux the launcher
does not replace itself: update with the package manager, or download the new AppImage.

Not done yet: Flatpak (Flathub review) and Snap (Snapcraft account). Both would wrap the
same build.
