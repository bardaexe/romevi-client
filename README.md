# ROME VI (Runtime Online Modding Engine VI)

The launcher for ROME VI, the Runtime Online Modding Engine VI multiplayer mod. It installs and updates the game runtime and the
ROME VI framework from the release or dev channel, keeps itself up to date, and
starts the game with **your own copy of the game files**.

> **Work in progress.** This launcher replaced the old Electron launcher. Channels, accounts
> and the play path are being moved over; until then parts of the window still show the
> launcher it was forked from.

> **No game is included.** ROME VI ships no game files, downloads none, and is not
> affiliated with Rockstar Games, Take-Two Interactive, or any other publisher.

## Channels

| Channel | For |
| --- | --- |
| Release | Everyone |
| Dev | Team members only (needs a ROME VI account with the dev role) |

Each channel is a signed package with its own runtime and framework, published on the
ROME VI update host. The launcher checks the signature, the channel and the version before
it installs anything, and never installs an older package over a newer one.

A package lists the third-party runtimes the game needs (the Direct3D 12 Agility SDK, DLSS,
Streamline, FSR, XeSS, SDL3 and DLSS Ray Reconstruction) with the SHA-256 of each file. Every
install, update and Fix and verify downloads them from their publishers, checks each against its
pinned SHA-256 and puts them in the build; a start puts back any that are missing or changed. The
downloads are kept in a cache shared by every build, so an update downloads only what changed. A
runtime that cannot be downloaded or does not match fails the job: the game does not run without
them.

The library lists only these channels, in this order: no filters, sorting or search. Each
entry shows what its feed offers now (its version, or that nothing is published yet).
Installing a channel comes with the update server; until then Install says so.

## Account

Settings → Account signs the launcher in to your ROME VI account through the portal's own
OAuth 2.0 server (client `romevi-launcher`; authorization code with PKCE over a loopback address,
as RFC 8252 describes). It opens the portal in your browser, where you sign in with your password
and approve; the browser then hands the launcher a one-time code it exchanges for its own tokens:
an access token for an hour, refreshed as needed with a refresh token that changes on every use.
Your password is never typed into the launcher, and its tokens can't change your password or
account. The portal's Account page lists signed-in launchers and can sign them out.

## Community benchmark

Every play session is measured from the game's own output and kept on the PC
(`<workspace>\bench\sessions.jsonl`); the Activity tab sums them up under **All your sessions**.
When a session of a channel build ends, the launcher sends it to the portal's benchmark under the
player's account: the channel and build, the PC's parts in whole numbers, the game settings and
the session's measurements, with names and folders removed. Settings › Privacy › **Share play
sessions** turns that off (it starts off for a player who had chosen "Never ask to share"); a
session can still be shared by hand from its report, which shows the exact text. The ROME VI portal
publishes the numbers without names, once several players have shared for a card, and the
launcher shows them as "Players with a card like yours". You can remove what you shared from the
portal's Account page. The rules are in the portal's `docs/bench.md`; the checks run here too, on
the same test files (`src-tauri/bench/`).

## Developer mode

Settings → Developer. It shows the Dev channel, the Mods page, Settings → Mods and Network,
and the build tools under Game and tools; without it they are hidden. Turning it on needs a
ROME VI account with the developer role (Settings → Account). The real protection for Dev builds is on the server: their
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
| `%APPDATA%\romevi\account.json` | Your sign-in (the launcher's own tokens, not your password) |
| `%APPDATA%\romevi\remembered\` | The last known server list, and your friends, conversations and tickets, so they show at once. Yours are encrypted for your Windows user, are deleted when you sign out, and are only a copy: deleting the folder loses nothing |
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

On Windows, if Rust's default is the GNU toolchain (`rustup show` says `windows-gnu`), the
build fails in `tauri-winres` (`windres: preprocessing failed`, worse in a folder with a space).
Use MSVC for this folder only: `rustup override set stable-x86_64-pc-windows-msvc`.

```sh
pnpm install
pnpm tauri dev     # run with hot reload
pnpm tauri build   # release build
```

Windows output: `src-tauri\target\release\romevi.exe` and
`src-tauri\target\release\bundle\nsis\ROME VI_<version>_x64-setup.exe`.

Check a change like CI does: `node scripts/ci.mjs` (see [CLAUDE.md](CLAUDE.md)).

## Releases

A push to `main` (or a pull request) is only checked, on Linux. A release is run by hand:
**Run workflow** on GitHub's Build workflow, or `gh workflow run build.yml --ref main`
(`.github/workflows/build.yml`). It checks again on both systems, builds Windows
and Linux (macOS is no longer built or released) and gives the build the next version: `major.minor` comes from
`src-tauri/tauri.conf.json`, and the patch counts up from the last `v*` tag. Bump `major.minor`
there to start a new series. Each platform publishes on its own, on the same count: a version
can have only the platforms that built, and **Run workflow** on GitHub can build just one. The files go on the portal's Downloads page, where players get
the launcher and its updater looks for new versions. The patch notes are the ones each
commit's message carries (AGENTS.md, "Patch notes"); correct them with
`python scripts/publish-to-portal.py notes <release id> notes.md`. The workflow needs the
repository secret `PORTAL_RELEASE_TOKEN` (the portal's release token).

Last, the version becomes a GitHub release on its tag `v<version>` (`scripts/github-release.py`), with the portal's
notes, `romevi.exe`, `romevi.AppImage` and `SHA256SUMS.txt`, taken from the portal and checked. When that job
fails, the portal's release stands: "Re-run failed jobs" makes the GitHub release, and running it again is
safe. The newest launcher is always at
`https://github.com/bardaexe/romevi-client/releases/latest/download/romevi.exe` (and `romevi.AppImage`).

A release that failed goes on where it stopped, by "Re-run failed jobs" or by a new run of the same
commit: tests that passed and launchers that were built for this very commit are taken from the earlier
run (`scripts/part.py`), the version stays, and what is on the portal already is left as it is.

## Where it came from

This launcher began as a fork of [VILauncher](https://github.com/dazacode/vilauncher) by the
VIPortLive team, itself a fork of
[Mandyhub](https://github.com/TheGameOnAddict/mandyhub-sinkfinger) by Zettrox, and has been
heavily changed since. Their copyright notices and credits are kept, as the GNU General Public
License requires.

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
- Fonts: Inter, Schibsted Grotesk and Vazirmatn (SIL Open Font License 1.1), Yellowtail
  (Apache License 2.0), via Fontsource

Everyone else in the history, and the libraries the launcher is built with, are credited in
[NOTICE.md](NOTICE.md).

## License

The launcher is partly free software and partly source-available:

- Every file that comes from VILauncher and Mandyhub, changed or not, is free software under
  the GNU General Public License, version 3 or later
  ([LICENSES/GPL-3.0-or-later.txt](LICENSES/GPL-3.0-or-later.txt)), with the additional terms
  in [ADDITIONAL-TERMS.md](ADDITIONAL-TERMS.md) for ROME VI's changes. That is most of the
  launcher.
- The files written for ROME VI that [LICENSE](LICENSE) lists (the online parts in
  `src-tauri/src/online/`, the friends and servers pages and a few others) are
  **source-available** under the ROME VI Source-Available License 1.0
  ([LICENSES/ROMEVI-1.0.md](LICENSES/ROMEVI-1.0.md)): you may read, build, change and
  contribute, but not redistribute them.
- Fonts keep their own licenses; the ROME VI name, logos and artwork are not licensed.

The complete source of every published launcher is in this repository at the tag of that
release (`v<version>`), and the ROME VI portal's Licenses page
(https://portal.romevi.net/licenses) and Settings > About > Licenses in the launcher say where.
Each source file names its license in its first lines; `python scripts/check-licenses.py`
checks them in CI. Contributing: [CONTRIBUTING.md](CONTRIBUTING.md).

## Trademarks

"ROME VI" and "Runtime Online Modding Engine VI" and the ROME VI logos are not licensed by any of
the licenses above. ROME VI is not affiliated with, approved or endorsed by the publisher of
the game it works with.
