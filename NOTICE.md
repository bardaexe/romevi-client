# ROME VI launcher: notices and credits

Copyright (c) 2026 ROME VI and the ROME VI contributors.
Portions copyright (c) the VILauncher and Mandyhub authors, listed below.

ROME VI (Rage Online Modding Engine VI) is not affiliated with, approved or endorsed by the
publisher of the game it works with. All game names and marks belong to their owners.

This file is built into the launcher (Settings > About > Licenses).

## License of this component

The root `LICENSE` file is the map. The launcher began as a fork of VILauncher, itself a fork
of Mandyhub: every file that comes from them, changed or not, is free software under the GNU
General Public License, version 3 or later (`LICENSES/GPL-3.0-or-later.txt`, with
`ADDITIONAL-TERMS.md` for ROME VI's changes). The files written for ROME VI that `LICENSE`
lists are under the ROME VI Source-Available License 1.0 (`LICENSES/ROMEVI-1.0.md`). Each
source file names its license in its first lines.

The complete source of the GPL files of every published launcher is in the launcher's
repository at the tag of that release (`v<version>`); the ROME VI portal's Licenses page
(https://portal.romevi.net/licenses) says where.

| Path | License |
|---|---|
| Every file not named below | `GPL-3.0-or-later` |
| The files listed in `LICENSE`, section 3 (`src-tauri/src/romevi/`, the friends and servers pages and others) | `LicenseRef-ROMEVI-1.0` |
| Fonts: Inter, Schibsted Grotesk, Vazirmatn | `OFL-1.1` |
| Font: Yellowtail | `Apache-2.0` |
| ROME VI name, logos, icons, backdrops | All rights reserved |

## Where the launcher comes from

| Project and authors | What is used | License |
|---|---|---|
| **Mandyhub** by Zettrox and the Mandyhub contributors, https://github.com/TheGameOnAddict/mandyhub-sinkfinger | The launcher's origin | GPL-3.0-or-later |
| **VILauncher** by the VIPortLive team (dazacode and contributors), https://github.com/dazacode/vilauncher | The fork this launcher started from | GPL-3.0-or-later |

## Credits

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

ROME VI's changes: the ROME VI contributors (see the commit history).

## Fonts and artwork

| Item | Author | License |
|---|---|---|
| Inter (via Fontsource) | Copyright 2016 The Inter Project Authors (https://github.com/rsms/inter) | OFL-1.1 |
| Schibsted Grotesk (via Fontsource) | Copyright 2023 The Schibsted-Grotesk Project Authors (https://github.com/schibsted/schibsted-grotesk) | OFL-1.1 |
| Vazirmatn (via Fontsource) | Copyright 2015 The Vazirmatn Project Authors (https://github.com/rastikerdar/vazirmatn) | OFL-1.1 |
| Yellowtail (via Fontsource) | Copyright (c) 2011 by Brian J. Bonislawsky DBA Astigmatic (AOETI) | Apache-2.0 |
| ROME VI name, logos, icons and backdrops | ROME VI | All rights reserved; not covered by any code license |

## Libraries

Built into the launcher: Tauri and about 590 Rust packages, and about 150 npm packages for the
window. Their licenses are MIT, Apache-2.0, ISC, BSD, Zlib, Unicode-3.0, 0BSD and
BlueOak-1.0.0, with MPL-2.0 (`cssparser`, `selectors`, `dtoa-short`, `option-ext`; unchanged,
source on crates.io) and BSL-1.0 (`clipboard-win`, `error-code`). The full list with every
license text, `THIRD-PARTY-LICENSES`, is generated at build time from `Cargo.lock` (by
`cargo about`, `src-tauri/about.toml`) and from the npm packages (by
`scripts/third-party-notices.mjs`), and is built into the launcher.
