# Design

The look of the launcher, as built for 2.1.0. This file and the screenshots in
[`design/screens/`](design/screens/) are the reference: when a merge or a refactor changes what
they show, the change must be deliberate. Values below are copied from the code; the code wins if
the two disagree, and then this file is fixed.

Tokens live in `src/styles.css` (`@theme`). Use the token classes (`text-body`, `bg-fill-2`,
`rounded-lg`, `ease-out`) before raw values.

## Window layout

- Two columns: the sidebar (`src/components/shell/sidebar.tsx`), then `<main>` with `bg-page`
  (`src/App.tsx`).
- Top of `<main>`: a 28 px drag strip with the window controls (`h-[28px]`, Windows only; macOS
  keeps its traffic lights over the sidebar), then the page nav row at `top-[28px] h-[52px]`,
  right-aligned with `pr-[53px]`.
- Pages other than Builds start below the nav: `pt-[80px]`, then one `border-t border-line`.
  Builds runs its art under the nav.
- Each page opens with a 24 px drag strip (`drag h-6`), then its header.
- Page columns:
  - Settings: `max-w-[640px] px-12 pb-16`, groups `space-y-10`.
  - Mods: `mx-auto max-w-[1120px] px-12`, cards in `grid-cols-[repeat(auto-fill,minmax(300px,1fr))] gap-4`.
  - Builds details (tabs): `max-w-[1280px] px-10 pb-16`.
- Page header: `font-display text-section font-semibold text-fg` (20/28), description
  `mt-1 text-secondary text-fg-3`.
- Spacing is the 4 px grid. Pages pad 40-48 px, groups 24-40 px apart, rows 12-18 px.

## Sidebar

One panel for every page, `bg-sidebar` (black in the dark look).

- Width open: `w-[clamp(232px,22vw,272px)]`. Folded (the rail): `--rail` is `64px` on Windows and
  `92px` on macOS (room for the traffic lights). `--edge: calc(var(--rail)/2 - 16px)` is where the
  icons start, so a 32 px icon sits on the rail's centre line both folded and open.
- The inside always keeps the open width; folding animates only the `<aside>` width
  (`transition-[width] duration-[250ms] ease-out`), so the panel slides over its contents and
  nothing reflows.
- Brand row: `h-[76px] items-end pl-(--edge)`; open shows `<Brand size="lg" />`, folded the 28 px
  `/logo.svg` (`rounded-[7px]`).
- Search (open): `pt-[24px] pr-[20px]`, field `h-9 rounded-md bg-fill-2`, hover/focus
  `bg-fill-3`, focus ring `ring-2 ring-accent/30`. The list filter sits inside the same field.
- Group labels: `text-[11px] leading-[16px] font-semibold tracking-[0.12em] uppercase text-fg-4`.
  Header height 34 px (first) / 40 px open, 0 / 25 px folded, animated (`transition-[height]
  duration-[250ms]`). Folded, a group break is a centred `h-px w-6 bg-fill-3` line.
- Project row: `h-[52px] gap-[12px] pr-[20px] pl-(--edge)`, avatar 32 px. Selection is a tile
  behind the row: `inset-y-[4px]`, open `rounded-lg`, folded a `w-[44px] rounded-[14px]` square.
  Selected `bg-fill-2`, hover `bg-fill-1`, keyboard focus `bg-fill-2` plus
  `shadow-[inset_0_0_0_2px_var(--color-focus)]`. Second line `text-[12px] leading-[16px]`.
- Rail grid: every folded item is a 44 px tile on a 52 px step, centred icons, 8 px between
  tiles. Search folded: a 60 px block, `pt-[16px]`, 44 px tile, icon 20 px `strokeWidth={1.75}`.
  Fold button: 44 px tile `rounded-[14px]`, `-m-[6px]` so it keeps a 32 px slot, icon 24 px
  `strokeWidth={1.5}`. Folded rows show their name in a tooltip on the right.
- Row tags: the outlined `UPDATE` / `DOWN` tag is `h-[18px] rounded-[4px] border text-[9px]
  font-bold tracking-[0.1em]` in `warn` / `bad`. The personal fps chip is `rounded-md bg-fill-2
  text-[11px]`.
- List edges fade only where there is more to scroll (`mask-image` with `--fade-top` up to 24 px,
  `--fade-bottom` up to 32 px). Scroll bars hidden.
- Footer: `pt-[22px] pr-[14px] pb-[22px]`; job, update and bulk cards above the fold button.
- The bulk card is also the queue of builds (#334, `builds-queue` shot): the projects waiting are
  flat rows under the one at work, `divide-y divide-line` with a top rule, name in `text-fg-2`
  and three 24 px icon buttons (up, down, remove) in `text-fg-3`; no handles, no drag. A
  queued project's main button reads `QUEUED` with a grey dot and a "remove from the queue"
  link in its status line.

### Settings in the sidebar

On Settings the same sidebar shows the sections (`src/features/settings/sections.tsx`,
`SettingsNav`) instead of the projects:

- Settings forces the sidebar open (`folded = collapsed && !settingsPage`); from the rail it
  unfolds with the normal 250 ms width animation and folds back on leaving.
- The project list fades out (`transition-opacity duration-200`, `inert`); the sections fade in
  over it at `top-[76px]` with `delay-75`.
- Heading "SETTINGS" in the group-label style, `pt-[28px]`.
- Section row: `h-[40px]`, text `text-body` (`font-semibold text-fg` current, `text-fg/70`
  others). Selection tile `inset-y-[2px] right-[10px] left-[calc(var(--edge)-6px)] rounded-lg
  bg-fill-2`, hover `bg-fill-1`. The current one also gets a 3 px accent bar on the window edge:
  `inset-y-[11px] left-0 w-[3px] rounded-r-full bg-accent`.
- The version line sits at the foot: `text-caption text-fg-4`.
- The chosen section is not saved between launches (starts at General).

## Top nav

`src/components/shell/top-nav.tsx`: BUILDS · MODS · SETTINGS.

- `font-display text-[16px] leading-[28px] font-bold tracking-[0.1em] uppercase`, `gap-[42px]`.
- No underline, no pill, no accent. The current page is told by brightness only:
  - over the art (Builds): `text-white`, others `text-white/55 hover:text-white/85`, with a soft
    `text-shadow` for legibility;
  - elsewhere: `text-fg`, others `text-fg-3 hover:text-fg-2`, no text-shadow.
- `transition-colors duration-150`.

## Typography

Inter for the interface, Schibsted Grotesk (`font-display`) for names and headings, Yellowtail
(`font-script`) only in the word "Launcher" of the wordmark, Cascadia Mono / SF Mono for
hashes, versions and paths.

| Token | Size / line |
| --- | --- |
| `text-caption` | 12 / 16 |
| `text-secondary` | 13 / 18 |
| `text-body` | 14 / 20 |
| `text-lead` | 16 / 24 |
| `text-section` | 20 / 28 |
| `text-title` | 28 / 34 |
| `text-hero` | 52 / 56 |

Fixed sizes in use: nav 16/28; group labels 11/16; row tags 9 px; hero build name
`text-[40px] leading-[46px] font-bold tracking-[-0.03em]`; hero lead `text-[15px] leading-[22px]`;
hero stats `text-[20px] leading-[24px] font-semibold` over `text-[12.5px]` labels; big action
button 17 px bold `tracking-[0.08em]` uppercase.

Sentence case everywhere except the nav, the group labels, the big action button and the row
tags (uppercase, tracked). Numbers that change use `tabular-nums`.

## Colour

Default look is dark graphite (`--color-ground #0c0b10`, `--color-page #0b0910`,
`--color-sidebar #000000`). Text `fg` `#f4f3f6` with `fg-2` 70 %, `fg-3` 56 %, `fg-4` 36 %.
Fills `fill-1..4` are white at 4 / 7 / 11 / 16 %; lines `line` 8 %, `line-2` 13 %. Other looks
(`light`, `paws`, the player's own themes in `src/lib/theme.ts`) override the same tokens only.

One accent, VIPortLive pink: `--color-accent #e0338a` (hover `#ea4598`), `accent-fg #ff8cc4`
for accent text on dark, `accent-art #ff8cc4` for accent text over the art, `accent-soft` for
tints, `--color-focus` for focus rings.

Accent is allowed for:
- the main action (`Button variant="primary"`, the hero's PLAY / DOWNLOAD button);
- on/selected state of controls: `Switch` checked, the Settings section bar, the project tab
  underline (`h-0.5 bg-accent`) (`Segmented` selects with a neutral `bg-fill-4` thumb, not accent);
- focus rings (`--color-focus`);
- something running: spinners, the working line, the dot on a folded row;
- small marks: the verified badge, links in text (`text-accent-fg` / `text-accent-art`), "Show
  all", a runtime chip for a build the player has (`border-accent/40 text-accent-fg`);
- the brand: the "Launcher" script word, the update screen's bar.

Accent is not used for: the top nav, headings, body text, large backgrounds, tooltips, cards.
Green / amber / red (`ok`, `warn`, `bad`) mean status only, never decoration.

## Shape

Radius tokens: `rounded-xs` 4 · `rounded-sm` 6 · `rounded-md` 8 · `rounded-lg` 12 ·
`rounded-xl` 16. Controls and buttons `rounded-md`, cards `rounded-lg`, dialogs `rounded-xl`,
rail tiles `rounded-[14px]`. `rounded-full` only for dots, switches, progress bars and the
round community logo.

Buttons (`src/components/ui/button.tsx`): `sm` `h-8 px-3 text-secondary`, `md` `h-9 px-4
text-body`, `lg` `h-12 rounded-lg`; variants `primary` (accent), `secondary` (`glass-thin`),
`ghost` (`text-fg-2 hover:bg-fill-2`), `danger`, `danger-solid`. Press: `active:translate-y-px`.

## Motion

- Easing: `--ease-out: cubic-bezier(0.22, 1, 0.36, 1)` (the `ease-out` class).
- Durations: 150 ms colour and hover; 200 ms opacity fades and dialogs; 250 ms the sidebar fold,
  row tiles and group headers; 300 ms the update bar's width and the tab underline spring;
  400 ms the art and the update screen's fade-in.
- Keyframes in `styles.css`: `fade-in`, `sheet-in` (24 px from the right), `busy` (bar
  shimmer, 1.6 s linear), `hint-nudge` (the Details chevron, 2.4 s), `vice-drift` (the update
  screen texture, one 240 px tile per 120 s).
- Reduced motion: `styles.css` cuts every animation and transition to 1 ms. Components also add
  `motion-reduce:transition-none` / `motion-reduce:animate-none`; the liquid logo draws one still
  frame; the community link only fades; the Vice City pattern and the bar shimmer hold still;
  the splash drops its zoom. Anything new must stay usable with nothing moving.

## Component patterns

- **Flat settings rows** (`src/components/ui/group.tsx`). Inside `FlatGroups` (the Settings
  page) a `Group` has no card: rows sit on the page between `divide-y divide-line border-y
  border-line`. Group title `text-lead font-semibold`, `pb-2`. `Row` is `min-h-16 py-[18px]
  gap-6`, label `text-lead text-fg`, hint `mt-1 text-secondary text-fg-3`, control on the right
  (`shrink-0 gap-2`); `stacked` puts the control under the label. Outside `FlatGroups` the same
  components draw a card: `rounded-lg border border-line bg-fill-1`, rows `min-h-13 px-4 py-3
  text-body`.
- **Cards** (mods, update notes, session reports, Your PC): `rounded-lg border border-line
  bg-fill-1`, padding 16-20 px, no shadow, no gradient.
- **Empty and error states**: centred column `max-w-[440px] text-center`; one quiet picture or a
  `size-8 text-fg-4` icon, a `font-display text-section` title, a `text-body text-fg-3` line,
  then at most one or two small buttons. Loading is a skeleton with `animate-pulse` blocks in
  `bg-fill-2/3`, shaped like the real content.
- **Tooltips are plain** (`src/components/ui/tooltip.tsx`): `rounded-md border border-line
  bg-raised/95 px-2.5 py-1.5 text-caption text-fg`, 350 ms delay, 8 px offset. Text only: no
  icons, no colour, no arrows, no rich cards. Use them for names of icon buttons and short
  explanations; anything the player must read goes on the page.
- **Status dots** are plain `size-2 rounded-full` in a status colour: no glow, no pulse.
- **Chips / tags** are small rectangles (`rounded-sm` or `rounded-[4px]`, 1 px border), never
  full pills.
- Missing data is left out, not shown as "unknown" (session report facts, hero stats).

### Not allowed

No pill-shaped nav or tags, no glows around text or cards, no gradient text, no gradient or
"aurora" backgrounds on pages, no glassy blobs, no emoji in UI text, no badges like "New", no
decorative icons in tinted squares, no uppercase tracked card titles, no coloured left-border
callouts. If it looks like a generated template, it is wrong.

The few soft effects that exist are deliberate and stay put: the primary button's accent
shadow, the brand mark's pink halo (`Brand size="lg"` and the update screen logo), the community
logo's drop shadow and faint pink bloom, the darkening gradients over the library art (for text
contrast), and the 3 px accent-to-amber line in the empty Mods picture.

## Screens

Screenshots are 1x PNGs from the browser mock, dark look, reduced motion, English. Names end in
`-windows` or `-macos` (`?platform=macos`: 92 px rail, no window buttons).

### Builds (library hero)

`src/features/library/library-view.tsx`.

- Art pinned under the whole page (`src/lib/backdrops.ts`, `.gta-art` in `styles.css`), darkened
  left and toward the bottom for the text.
- Text column bottom-left: `w-[min(calc(600px*var(--ui)),calc(100%-96px))] px-[56px]
  pt-[96px]`, scaled by `zoom: var(--ui)` (0.8). GTA VI logo, avatar 48 px + name, lead sentence
  (`max-w-[460px]`), PLAY button (`h-[54px] w-[220px] rounded-lg`, accent) with a 54 px kebab,
  a status line with a plain dot, then the stats row (figures split by `border-white/20`, 22 px
  either side).
- A build that plays with a Vice Mods VI preset: its library row's second line is "Mods: Driving · 2" (nothing
  when None); that is the row's only addition. Its Overview has one *Mods* group, one row: "Preset" and the same
  `Select` as the Mods tab (None = the launcher's own clean Play; a preset = Play through Vice Mods VI with it).
  There is no "Play with mods" switch and no second Play button. While the app isn't ready the row holds the
  step's line and button instead. Play with a preset while signed out opens "Sign in to play with mods" (Open
  Vice Mods VI, Cancel); the first Play with a preset says once that Vice Mods VI's "Always allow from VILauncher"
  (Settings › Game installs) skips its question. When the launcher's save or cache folder is in OneDrive or
  behind a folder link (vm6's loader refuses those), the row's hint says once that modded play keeps its own saves.

![Builds, the Mods row](design/screens/builds-mods-row-windows.png)
![Builds, sign in to play with mods](design/screens/builds-mods-signin-windows.png)
- Community link (Fluxer) in the bottom-right corner: `absolute right-[36px] bottom-[36px]
  size-16`, `<LiquidLogo size={64} speed={2.4} finish="gloss" />`
  (`src/components/brand/liquid-logo.tsx`, WebGL; a static SVG lens without WebGL). It pours in
  once (spring `560ms cubic-bezier(.3,1.75,.45,1)`, droplet shape settles over 680 ms), swells to
  `scale 1.08` and stirs on hover or focus. Its label is a plain `Tooltip side="left"`.
- Scrolling raises the details sheet (`#library-details`): it covers the art, its top corners go
  from 24 px to square, and a sticky 80 px bar fades in under the nav.
- A "Details" hint with a nudging chevron shows when the pointer nears the bottom.

![Builds, Windows](design/screens/builds-windows.png)
![Builds, macOS](design/screens/builds-macos.png)

Folded rail (left 400 px of the window):

![Rail, Windows](design/screens/builds-rail-windows.png) ![Rail, macOS](design/screens/builds-rail-macos.png)

Launcher update limited by GitHub (`?update=limited`): the card at the foot of the sidebar
(`src/features/shared/launcher-update.tsx`):

![Update limited](design/screens/builds-update-limited-windows.png)

### What's new card

`src/features/library/update-notes.tsx`, on the Overview tab when a build has an update. A card,
closed by default: "What's new" (`text-lead font-semibold`), the target and current commits in
mono, a chevron, and a ghost "Later". Open: the commit titles (`text-body leading-[22px]`,
two lines at most, `max-w-[72ch]`) with short hashes (`font-mono text-caption text-fg-4`),
"Show all" in `text-accent-fg`, merge commits hidden behind a checkbox, a link to the exact
comparison.

![What's new](design/screens/builds-whats-new-windows.png)

### Session report

`src/features/bench/session-report.tsx`, Activity tab. One card per session: date, build (mono;
an unknown build is dotted-underlined with a tooltip saying why it can't be shared), length,
how it ended (`text-bad` with an icon only for a crash), Share as a ghost button. FPS figures in
`text-lead font-semibold`; when every figure is the same only one shows. The bands bar is
`h-2 rounded-full`. Details in three columns (`md:grid-cols-[repeat(3,minmax(0,20rem))]
gap-x-10 gap-y-5`). Facts with no value are left out; the trouble counters show only when
non-zero, else one "clean" line.

![Session report](design/screens/builds-session-report-windows.png)

### Mods

`src/features/library/mods-view.tsx`, from the ViL-mods catalog, then the mods of the community
mod catalog's feed (`src-tauri/src/mod_catalog.rs`; mock `src/dev/mock-catalog.ts`,
`?catalog=empty|sample|offline|newer`; `sample` ends with two feed mods).

- Header with an icon-only refresh button (`size="icon-sm" variant="ghost"`).
- Mods are per build. Vice Mods VI installs and runs them (`src-tauri/src/vice_mods.rs`, `vicemods_bridge.rs`,
  `vicemods_status.rs`; mock `?vicemods=missing|signedout|notlinked|ready|unknown|downloading|failed`, where
  Belobug is the mock's larp build). A preset is one of the app's profiles; the launcher keeps only which one each
  build plays with (`vicemods_presets` in the settings) and never a mod list of its own.
- The step row, only while the app isn't ready for the build shown: one `text-body` line and one `size="sm"`
  button, a `border-line` rule below. Missing: "Mods are installed and run by Vice Mods VI, a free mod manager."
  *Get Vice Mods VI* (asks first: version, size, the SHA-256 check). Signed out: "Sign in to Vice Mods VI to
  install mods." *Open Vice Mods VI*. Not linked: "Vice Mods VI hasn't set up {build} yet." *Set up in Vice Mods
  VI* (`vicemods://games/detect`; the build is already in the launcher's list). Unknown (an older app, no status
  file): "Mods are installed and run by Vice Mods VI." *Open Vice Mods VI*. Off Windows: "Vice Mods VI runs on
  Windows only." with no button. No paths, no copy buttons, no notes about saves.
- Left, the installed builds (`w-56`): name `text-body` and one `text-caption text-fg-3` line, the preset and its
  mods on ("Driving · 2") or "None"; a build no loader starts is at 55% with "Mods aren't available for this build
  yet". The picked one is `bg-fill-2`.
- Right, the build: its name `font-display text-lead`, then (when the app lists presets) "Preset", the `Select`
  (None (no mods), the presets, New preset… (a name dialog), Import a preset code…; each only when the app's
  `supports` has it) and a ghost *Edit in Vice Mods VI*. Then a `Segmented` Installed | Browse.
- Installed: the preset's mods as flat rows (`divide-y divide-line border-y`): name `text-body`, version mono
  `text-caption text-fg-4`, a `Switch` (`vicemods://profile/<id>/mod/...`), and "Not for {runtime}: …" in
  `text-caption text-fg-3` when the mod's loaders don't include the build's. "Load order is set in Vice Mods VI."
  in `text-caption text-fg-4` when two or more are on. Before the app is ready it is one line, and the tab opens on
  Browse.
- Browse: the catalogs filtered to mods that work with the build, a *Show all* `Switch` above.
- Last on the page, VISE as one drill-in row, *Script mods (VISE)* (`src/features/library/vise-section.tsx`,
  `src-tauri/src/vise.rs` and `vise_mods.rs`; mock `?vise=missing|installed|update|managed`): label `text-body`, its
  state in one `text-secondary text-fg-3` line, a `ChevronRight`, `border-y border-line`. On a build Vice Mods VI
  manages (set up there per its status file, or vm6's VISE Menu package in the program or game folder) the line says
  "Script mods for this build are managed in Vice Mods VI." and the launcher never installs, turns on or updates its
  own VISE there; the row opens only to remove a launcher VISE still there, or to pick another build.
- Behind it, the VISE page (a Back link) for one build, chosen with a `Select` when several are installed: title,
  one line, Install `size="sm"`, or a ghost icon Remove (asks first) and a `Switch`. Then the mods as flat rows
  (`divide-y divide-line border-y`): name `text-body` (`text-fg-3` when off), `owner/repo` (opens its page) and the
  version mono in `text-caption`, a plain "Update available: x" with a ghost Update (asks first), Remove, `Switch`.
  Then a ghost "Add a mod from GitHub": a dialog with the repository field and the one line warning that .asi mods
  are programs; when several files fit, the same dialog lists them as plain rows to pick. No badges; the update of
  VISE itself happens before Play and the line says "Updated to x". Off Windows the line says VISE support comes
  later, with no button.
- Vice Mods VI's mods (`catalog: "vicemods"`) come after ViL-mods' and before the feed's, with "Works with" its
  loaders (larp, Darner, ReVIctory). The card has one button: *Install* (`size="sm"`), or *Manage* (ghost) with
  "Installed" in the status line once the app has it. Ready: the app's install link, into the build's preset.
  Otherwise *Before you install {mod}*: the step's line and button; the dialog watches the app and its button
  becomes *Install {mod}* once ready. Clicking the card (or its name) opens its vicemods6.com page; there is no
  separate Open page on these cards. Other catalogs' cards keep one ghost *Open page*.
- Card: every card has the same frame, so cards side by side line up: a 2:1 picture on top (the thumbnail,
  `object-cover`, or the name's initial on `bg-fill-2`, a `border-line` rule below), icon 40 px `rounded-md` (or the
  initial on `bg-fill-3`), name `text-body font-semibold`, version mono `text-caption text-fg-4`, authors, a summary
  of always two lines `text-secondary text-fg-2`, one status line (Installed, Needs x; blank when neither),
  "Works with" runtime chips (a "No build loads it yet" chip when none), then the meta line and the action.
- A feed card's icon is the author's GitHub picture.
- A feed card has no "Works with" (the feed doesn't say); its meta line starts with the grade
  ("Grade A", `font-medium text-fg-2`, tooltip on what the grade means). Builds in the feed are
  not shown: they are on the Builds page.
- Empty (no mods from either catalog): the three-card picture (`EmptyShelf`, 176 x 120), title, line, the builds that load
  mods, and the "Made a mod?" link (the page's only link to GitHub).
- Offline: `CloudOff` icon, title, line, Retry. An old catalog adds a `text-warn` line.

![Mods, sample](design/screens/mods-sample-windows.png)
![Mods, sample, macOS](design/screens/mods-sample-macos.png)
![Mods, empty](design/screens/mods-empty-windows.png)
![Mods, offline](design/screens/mods-offline-windows.png)
![Mods, Vice Mods VI ready: a build's preset](design/screens/mods-vm-ready-windows.png)
![Mods, Browse for a build](design/screens/mods-vm-browse-windows.png)
![Mods, Vice Mods VI missing](design/screens/mods-vm-missing-windows.png)
![Mods, signed out](design/screens/mods-vm-signedout-windows.png)
![Mods, build not set up](design/screens/mods-vm-notlinked-windows.png)
![Mods, older Vice Mods VI](design/screens/mods-vm-unknown-windows.png)
![Mods, Before you install](design/screens/mods-vm-before-install-windows.png)
![Mods, VISE with an update](design/screens/mods-vise-windows.png)
![Mods, a build Vice Mods VI manages](design/screens/mods-vise-managed-windows.png)

### Settings

`src/features/settings/settings-view.tsx` draws one section at a time as flat rows; the sidebar
chooses which (see above). Section title in `font-display text-section`, groups `space-y-10`.
Changing section scrolls the pane to the top.

![Settings, General](design/screens/settings-general-windows.png)
![Settings, General, macOS](design/screens/settings-general-macos.png)
![Settings, Appearance](design/screens/settings-appearance-windows.png)
![Settings, Graphics](design/screens/settings-graphics-windows.png)

### Update screen

`src/features/updater/update-screen.tsx` (logic in `screen.ts`), in its own borderless
460 x 280 window (`src-tauri/src/update_screen.rs`); mock: `?view=updater&update=available`
or `&update=fail`.

- `bg-ground` with the Vice City pattern (`public/patterns/vice.svg`, eight 24 px line icons on
  a 240 px tile) at `opacity-[0.075]`, masked clear in the middle
  (`radial-gradient(ellipse_at_center,transparent_22%,...)`), drifting diagonally over 120 s.
- One centred group, `max-w-[340px]`: logo `size-16 rounded-[16px]`, the wordmark (VI 21 px,
  Launcher 26 px script), one status line `text-[13px] leading-[18px] font-medium text-white/78`,
  then a `h-[3px]` bar (`max-w-[280px]`, track `bg-white/10`, fill `#e0338a`) with percent and
  bytes in `text-[11px] text-white/42` under it. The numbers keep their row so nothing jumps.
- While downloading, a small close button top right (`size-7`, `text-white/35`). On failure:
  the reason (two lines at most), Try again (primary `sm`) and Not now (ghost `sm`).
- Downloaded: 900 ms on the full bar, then restart. No other copy, no changelog here.

![Update screen, downloading](design/screens/updater-downloading-windows.png)
![Update screen, failed](design/screens/updater-failed-windows.png)

### Game splash

`src-tauri/src/splash.rs`, Windows only, not in the browser mock (no screenshot). The game's own
`SplashScreenImage` from `MicrosoftGame.Config`, `object-fit: contain` on its `BackgroundColor`,
full screen, no cursor. Fades in over 700 ms (`cubic-bezier(.33,0,.2,1)`) while the picture
settles from `scale(1.015)` over 2400 ms (`cubic-bezier(.16,1,.3,1)`); stays until the game
window has shown for 1.5 s (4 s at most waiting for fullscreen to drop its frame, 180 s in all);
fades out over 900 ms (`cubic-bezier(.65,0,.35,1)`). A click lets it go. Reduced motion: no zoom.

## Screenshots: regenerate and compare

`scripts/design-snapshots.mjs` (`pnpm design:shots`) drives a Chrome or Edge already on the PC
through the DevTools protocol; no npm dependencies. It needs the dev server.

```sh
pnpm dev                                  # mock at http://localhost:1420
pnpm design:shots                         # all screens into docs/design/screens/
pnpm design:shots --only settings,mods    # names starting with these
pnpm design:shots --url http://localhost:1421 --out /tmp/shots
```

`CHROME_PATH` picks the browser. Shots use a fresh profile, reduced motion and the default dark
look, so most PNGs repeat exactly from run to run.

After a big merge:

1. Regenerate: `pnpm design:shots`.
2. `git status docs/design/screens` / `git diff --stat docs/design/screens` lists the screens that
   changed. Open the old and new image side by side (GitHub's and VS Code's image diff do this);
   ImageMagick, if installed: `git show HEAD:docs/design/screens/X.png > old.png && magick
   compare old.png docs/design/screens/X.png diff.png`.
3. A change nobody meant: fix the code, using this file. A change that was meant: commit the new
   PNGs and update this file in the same commit.

Expected noise: the session report's dates and the "try again after" time follow the clock, and
the installed builds' avatars in the mock sometimes load and sometimes don't.

Without a Chrome or Edge: run `pnpm dev`, open each URL below in a browser at 1280 x 800 (DevTools
device toolbar, 100 % zoom), set the state, and save a screenshot under the same name.

| File | URL (append `&platform=macos` for `-macos`) | Then |
| --- | --- | --- |
| `builds` | `/` | |
| `builds-rail` | `/` | fold the sidebar; keep the left 400 px |
| `builds-whats-new` | `/?select=avatarmanz/VIctory-7900XTX` | scroll to details, open What's new |
| `builds-session-report` | `/?select=Belobug/VIctory-Belobug-AMD` | Activity tab, scroll to Recent sessions |
| `builds-update-limited` | `/?update=limited` | keep the sidebar (272 px) |
| `mods-*` | `/?catalog=sample` (or `empty`, `offline`; `&vicemods=installed`; `&vise=update`) | MODS |
| `settings-*` | `/` | SETTINGS, then the section |
| `updater-*` | `/?view=updater&update=available` (or `fail`) | window 460 x 280 |
