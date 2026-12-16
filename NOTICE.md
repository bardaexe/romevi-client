# ROME VI launcher: credits and notices

Copyright (c) 2026 ROME VI and the ROME VI contributors.
Portions copyright (c) the VILauncher and Mandyhub authors, and the other authors below.

The launcher is free software under the GNU General Public License, version 3 or later
(`LICENSE`). It is built on the work of many other people. This file names them, says what of
theirs is in the launcher and where, and keeps the notices their licenses ask for. It is built
into the launcher (Settings > About > Licenses).

ROME VI (Rage Online Modding Engine VI) is not affiliated with, approved or endorsed by the
publisher of the game it works with. All game names and marks belong to their owners.

## Credits

### Where the launcher comes from

| Project and authors | What ROME VI uses | License |
|---|---|---|
| **VILauncher** by the VIPortLive team (dazacode and contributors), https://github.com/dazacode/vilauncher | The launcher this one began as a fork of; most files still carry its code, changed by ROME VI | GPL-3.0-or-later |
| **Mandyhub** by Zettrox and the Mandyhub contributors, https://github.com/TheGameOnAddict/mandyhub-sinkfinger | VILauncher's own origin | GPL-3.0-or-later |

From VILauncher and Mandyhub, as credited there:

- Mandyhub by Zettrox and the Mandyhub contributors
- VILauncher by the VIPortLive team
- Launcher redesign by ellion369
- macOS port by Dolo22
- Linux support by karrot0
- Save picker, checkpoints, presets and build tracking by TheGameOnAddict
- Brazilian Portuguese translation and renamed-program detection by ySKELLETONX (GUILHERME
  THEILACKER)
- Hungarian translation by akosd127
- What's new for project updates by neocromicon
- Changes tab and save protection by Matartos
- PS4 and PS5 controller support by donpolloasd
- Safety feedback and the trust notice before a first install by GTA SIX Whispers

Everyone else whose commits are in the launcher's history, by the name in their commits:
dazacode (Daza), Zettrox, TheGameOnAddict, Karrot (karrot0), Louisreed, Sym3d, Danial Shirali,
Elliot, arno721, 0xSAW, Maxim Mudryi, ShyVortex, all3n1k, yasserxb.

### Code adapted from other projects

| Project and authors | What ROME VI uses, and where | License |
|---|---|---|
| **XSEmu** by zortos293, https://github.com/zortos293/XSEmu | Version 0.5.3, its launcher's C++ sources, adapted to Rust: version picking (`launcher/src/core/RunnerManager.cpp` → `src-tauri/src/launcher/version_pick.rs`), runner updates (`RunnerUpdate.cpp` → `src-tauri/src/versions.rs`), progress parsing (`ProgressParsers.cpp` → `src-tauri/src/progress.rs`), save transfer and the Windows save container (`SaveTransfer.cpp`, `SaveWgs.cpp` → `src-tauri/src/saves.rs`, `src-tauri/src/save_wgs.rs`), hardware details (`HardwareInfo.cpp` → `src-tauri/src/platform/d3d12.rs`), the native window (`NativeWindow.cpp` → `src-tauri/src/platform/windows_bar.rs`), the in-game bar (`launcher/src/shell/FloatingBar.cpp` → `src-tauri/src/ingame_bar.rs`) and its larp runner's launch profiles (→ `src-tauri/src/launch_profile.rs`) | GPL-3.0-or-later |
| **Ignition** by femurfracture, https://github.com/femurfracture/Ignition (formerly `zro-zro-zro-zro/Ignition`) | Its C# sources, adapted: the game settings editor (`LarpSettings.cs`, `MainForm.Graphics.cs` → `src-tauri/src/larp_settings.rs`), the launch options it offers (`MainForm.Graphics.cs`, `MainForm.Features.cs` → `src-tauri/src/launch_profile.rs`), ReShade looks (`ReShade.cs` → `src-tauri/src/reshade.rs`), the quit hotkey (`QuitHotkey.cs` → `src-tauri/src/quit_hotkey.rs`) and save transfer (`Saves.cs`, `SavesPage.cs` → `src-tauri/src/save_transfer.rs`, `src/features/dialogs/save-transfer.tsx`) | MIT, Copyright (c) 2026 femurfracture (notice below) |
| **larp** and its contributors | The runtime's environment variables, from its `docs/environment-variables.md` and its own launchers and setup guide (→ `src-tauri/src/launch_profile.rs`) | GPL-3.0-or-later |
| **Dashboard Icons** by homarr-labs, https://github.com/homarr-labs/dashboard-icons | The vector of the game's logo (`svg/grand-theft-auto-vi.svg`) behind `public/gta6/logo.svg`, with palm silhouettes added. The logo itself belongs to its owner | Apache-2.0 |

### Fonts

| Font | Author | License |
|---|---|---|
| Inter (via Fontsource) | Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) | OFL-1.1 (`LICENSES/OFL-1.1.txt`) |
| Schibsted Grotesk (via Fontsource) | Copyright 2023 The Schibsted-Grotesk Project Authors (https://github.com/schibsted/schibsted-grotesk) | OFL-1.1 |
| Vazirmatn (via Fontsource) | Copyright 2015 The Vazirmatn Project Authors (https://github.com/rastikerdar/vazirmatn) | OFL-1.1 |
| Yellowtail (via Fontsource) | Copyright (c) 2011 by Brian J. Bonislawsky DBA Astigmatic (AOETI) | Apache-2.0 (`LICENSES/Apache-2.0.txt`) |

### Libraries

Built into the launcher: Tauri and about 590 Rust packages, and about 150 npm packages for the
window. Their licenses are MIT, Apache-2.0, ISC, BSD, Zlib, Unicode-3.0, 0BSD and
BlueOak-1.0.0, with MPL-2.0 (`cssparser`, `selectors`, `dtoa-short`, `option-ext`; unchanged,
source on crates.io) and BSL-1.0 (`clipboard-win`, `error-code`). The full list with every
license text, `THIRD-PARTY-LICENSES`, is generated at build time from `Cargo.lock` (by
`cargo about`, `src-tauri/about.toml`) and from the npm packages (by
`scripts/third-party-notices.mjs`), and is built into the launcher.

ROME VI's changes and its own files: the ROME VI contributors (see the commit history).

## License of the launcher

Every file of this repository is free software under the GNU General Public License, version 3
or later (`LICENSE`, also in `LICENSES/GPL-3.0-or-later.txt`): the files that came from
VILauncher and Mandyhub, the files written for ROME VI, and the code adapted from XSEmu. The MIT
code adapted from Ignition keeps its notice below, which the GPL allows. Each source file names
its license in its first lines.

The complete source of every published launcher is in https://github.com/bardaexe/romevi-client
at the tag of that release (`v<version>`); the ROME VI portal's Licenses page
(https://portal.romevi.net/licenses) says where to find the source of every part of ROME VI.

Not covered by the GPL:

- the names "ROME VI" and "Rage Online Modding Engine VI" and the ROME VI logos, icons and
  backdrops (`TRADEMARKS.md`);
- the game's artwork and logo the library page shows (`public/gta6/`, `assets/gta6-src/`): they
  belong to Rockstar Games / Take-Two Interactive and are shown only to identify the game;
- VIPortLive's logomark (`assets/viport-logomark.*`), which belongs to the VIPortLive team;
- the fonts, under their own licenses above.

## License texts

### MIT: Ignition

> MIT License
>
> Copyright (c) 2026 femurfracture
>
> Permission is hereby granted, free of charge, to any person obtaining a copy
> of this software and associated documentation files (the "Software"), to deal
> in the Software without restriction, including without limitation the rights
> to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
> copies of the Software, and to permit persons to whom the Software is
> furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all
> copies or substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
> IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
> FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
> AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
> LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
> OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
> SOFTWARE.

The texts of the GPL, the SIL Open Font License and the Apache License are in `LICENSES/`.
