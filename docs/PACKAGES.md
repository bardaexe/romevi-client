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
| AUR | `packaging/aur/PKGBUILD`, `.SRCINFO` (`vilauncher-bin`, repackages the `.deb`) | `yay -S vilauncher-bin` | the `AUR_SSH_PRIVATE_KEY` secret |
| winget | in microsoft/winget-pkgs (`dazacode.VILauncher`) | `winget install dazacode.VILauncher` | the first version merged there, and the `WINGET_TOKEN` secret |

The Linux build job also builds and installs `vilauncher-bin` on Arch Linux from that build's
`.deb`, so a PKGBUILD that stops fitting the `.deb` fails CI.

## Setting up the AUR

1. Make an account on https://aur.archlinux.org and add an SSH public key to it
   (`ssh-keygen -t ed25519 -f aur -C vilauncher-aur`, paste `aur.pub` into *My Account*).
2. Put the private key (`aur`) in the repository secret `AUR_SSH_PRIVATE_KEY`.
3. The next release creates `vilauncher-bin`. To publish the current version now, rerun the
   last release's **Update the package managers** job.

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
