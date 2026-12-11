# ROME VI (Rage Online Modding Engine VI)

The launcher for ROME VI, the Rage Online Modding Engine VI multiplayer mod. It installs and updates the game runtime and the
ROME VI framework from the release, beta, alpha or dev channel, keeps itself up to date, and
starts the game with **your own copy of the game files**.

> **Work in progress.** This launcher is replacing the old Electron launcher
> (leonidamp-client). Channels, accounts and the play path are being moved over; until then
> parts of the window still show the launcher it was forked from.

> **No game is included.** ROME VI ships no game files, downloads none, and is not
> affiliated with Rockstar Games, Take-Two Interactive, or any other publisher.

## Channels

| Channel | For |
| --- | --- |
| Release | Everyone |
| Beta | Players who want the next release early |
| Alpha | Testers |
| Dev | Team members only (needs a ROME VI account with the dev role) |

Each channel is a signed package with its own runtime and framework, published on the
ROME VI update host. The launcher checks the signature, the channel and the version before
it installs anything, and never installs an older package over a newer one.

The library lists only these channels, in this order: no filters, sorting or search. Each
entry shows what its feed offers now (its version, or that nothing is published yet).
Installing a channel comes with the update server; until then Install says so.

## Developer mode

Settings → Developer. It shows the Dev channel, the Mods page, Settings → Mods and Network,
and the build tools under Game and tools; without it they are hidden. Turning it on needs a
ROME VI account with the developer role. Account sign-in isn't in this launcher yet, so for
now it stays locked for everyone. The real protection for Dev builds is on the server: their
feed and downloads need a member's download token.

## Requirements

- Windows 10 or 11, 64-bit, with WebView2 (it ships with Windows; the installer fetches it if
  missing)
- Your own copy of the game

The tree also builds for macOS and Linux.

## Data folders

| Path | Holds |
| --- | --- |
| `%LOCALAPPDATA%\romevi` | Installed channels, shader caches, saves and profiles (`data`), logs. The install folder can be changed in Settings. |
| `%APPDATA%\romevi\settings.json` | Settings |
| `%APPDATA%\romevi\languages\` | Installed language packs |

Updates never touch saves, settings or caches.

## Languages

The launcher is in English. Anyone can translate it: **Settings → Appearance → Languages →
Export template…**, translate the file, then **Import language…**. A pack may be partial;
what it leaves out stays English. See [docs/I18N.md](docs/I18N.md). The translations the
upstream launcher shipped are in [languages/](languages/).

## Build from source

Needs Node.js 22, pnpm 10 and Rust stable (on Windows the MSVC toolchain). The UI also runs
in a plain browser with a mock backend during development.

```sh
pnpm install
pnpm tauri dev     # run with hot reload
pnpm tauri build   # release build
```

Windows output: `src-tauri\target\release\romevi.exe` and
`src-tauri\target\release\bundle\nsis\ROME VI_<version>_x64-setup.exe`.

Check a change like CI does: `node scripts/ci.mjs` (see [CLAUDE.md](CLAUDE.md)).

## Where it came from

ROME VI is a fork of [VILauncher](https://github.com/dazacode/vilauncher) by the VIPortLive
team, itself a fork of [Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) by
Zettrox. Their copyright notices and credits are kept, as the GPL requires.

## Credits

ROME VI team.

From VILauncher and Mandyhub:

- Mandyhub by Zettrox and the Mandyhub contributors
- VILauncher by the VIPortLive team
- Launcher redesign by ellion369
- macOS port by Dolo22
- Linux support by karrot0
- Save picker, checkpoints, presets and build tracking by TheGameOnAddict
- Brazilian Portuguese translation and renamed-program detection by ySKELLETONX
- Hungarian translation by akosd127
- What's new for project updates by neocromicon
- Changes tab and save protection by Matartos
- PS4 and PS5 controller support by donpolloasd
- Safety feedback and the trust notice before a first install by GTA SIX Whispers
- Fonts: Inter and Schibsted Grotesk (SIL Open Font License), Yellowtail (Apache License
  2.0), via Fontsource

## License

GPL-3.0-or-later. The licence file is being rewritten and comes back with the new legal text.
