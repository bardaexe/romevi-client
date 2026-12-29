# Design

The look of the launcher, as built for 2.1.0. This file and the screenshots in
[`design/screens/`](design/screens/) are the reference: when a merge or a refactor changes what
they show, the change must be deliberate. Values below are copied from the code; the code wins if
the two disagree, and then this file is fixed.

Tokens live in `src/styles.css` (`@theme`). Use the token classes (`text-body`, `bg-fill-2`,
`rounded-lg`, `ease-out`) before raw values.

## Window layout

- As in the portal (`romevi-portal web/src/layouts/app-shell.tsx`): one bar across the whole
  window, then three columns below it: the sidebar (`src/app/shell/sidebar/sidebar.tsx`), `<main>`,
  and from `xl` (1280 px) the friends rail, the sidebar's mirror (see [Friends](#friends))
  (`src/App.tsx`, `#app-shell`).
- The bar: `h-16 border-b border-line`, frosted (`bg-page/55 backdrop-blur-lg`). The logo
  (`<Brand size="lg" />`) on the left at `ps-4`, level with the sidebar's icons (macOS `ps-[88px]`:
  its traffic lights sit at the bar's left end, `trafficLightPosition` 20, 26 in
  `tauri.macos.conf.json`). On the right the page nav and, below `xl`, the friends button (`pe-6`), then the window controls in the corner (`self-start`, 28 px tall, Windows and Linux).
  The whole bar drags the window.
- The side panels are frosted glass too: `bg-page/55 backdrop-blur-lg` with their hairline
  (`border-e` / `border-s border-line`). 16 px of blur, under the 20 px where blur gets costly;
  nothing is animated through it but the sidebar's fold.
- Behind the window: on Builds, the art (`src/app/shell/backdrop.tsx`), so the bar and the
  panels show it blurred and the page shows it clear; on other pages the page colour.
- Each page opens with a 24 px drag strip (`drag h-6`), then its header.
- Page columns: every page below the bar uses one column, `PAGE_COLUMN` in `src/lib/layout.ts`:
  `w-full px-12`, the whole width between the sidebar and the friends rail, as the portal's
  (Settings, Servers, Mods, a build's details and its header). Groups inside Settings are
  `space-y-10`. Long hints and descriptions stop at `max-w-[680px]` for a readable line.
- Page header: `font-display text-section font-semibold text-fg` (20/28), description
  `mt-1 text-secondary text-fg-3`.
- Spacing is the 4 px grid. Pages pad 40-48 px, groups 24-40 px apart, rows 12-18 px.

## Sidebar

One panel for every page, below the bar. Frosted glass (`bg-page/55 backdrop-blur-lg`), set off
from the page by a hairline only (`border-e border-line`), so the page stays the focus.

- Width open: `w-[clamp(232px,22vw,272px)]`. Folded (the rail): `--rail` is `64px` (macOS too:
  its traffic lights are in the bar now). `--edge: calc(var(--rail)/2 - 16px)` is where the
  icons start, so a 32 px icon sits on the rail's centre line both folded and open.
- The inside always keeps the open width; folding animates only the `<aside>` width
  (`transition-[width] duration-[250ms] ease-out`), so the panel slides over its contents and
  nothing reflows.
- No brand row: the logo is in the bar above (`<Brand size="lg" />`: the ROME VI mark, `/logo.png`,
  36 px tall, then "ROME VI" and "Launcher" in script). The list starts right under the bar.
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
- Developer mode adds a placeholder under Dev (`builds-devmode` shot): **Add your own build**, a
  row-shaped button with the project row's tile, height and spacing, where the avatar is a 32 px
  dashed square (`border-dashed border-line-2`, `Plus` 16 px, `text-fg-3`), the name in `text-fg-2`
  and the line in `text-fg-4`. It picks a package folder; the build then lists as **Custom build**
  ("Your own build · from its folder", `builds-custom` shot), and the placeholder goes. The
  build's menus add "Choose another folder…" and "Remove from the list" at the top.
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

`src/app/shell/top-nav.tsx`, in the bar on the right: PLAY · SERVERS · MODS · SETTINGS (MODS in Developer mode only). PLAY opens the Builds page (`library` view); only the nav's label says Play.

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
(`light`, `paws`, the player's own themes in `src/state/theme.ts`) override the same tokens only.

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
- **Cards** (update notes, session reports, Your PC): `rounded-lg border border-line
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
contrast).

## Screens

Screenshots are 1x PNGs from the browser mock, dark look, reduced motion, English. Names end in
`-windows` or `-macos` (`?platform=macos`: the logo after the traffic lights, no window buttons).

### Builds (library hero)

`src/features/library/library-view.tsx`.

- Art behind the whole window (`src/app/shell/backdrop.tsx`, framed by `src/lib/backdrops.ts`,
  `.gta-art` in `styles.css`), darkened left and toward the bottom for the text; the bar and the
  side panels frost it.
- Text column bottom-left: `w-[min(calc(600px*var(--ui)),calc(100%-96px))] px-[56px]
  pt-[40px]`, scaled by `zoom: var(--ui)` (0.8). GTA VI logo, avatar 48 px + name, lead sentence
  (`max-w-[460px]`), PLAY button (`h-[54px] w-[220px] rounded-lg`, accent) with a 54 px kebab,
  a status line with a plain dot, then the stats row (figures split by `border-white/20`, 22 px
  either side).
- Community link (Fluxer) in the bottom-right corner: `absolute right-[36px] bottom-[36px]
  size-16`, `<LiquidLogo size={64} speed={2.4} finish="gloss" />`
  (`src/components/brand/liquid-logo/liquid-logo.tsx`, WebGL; a static SVG lens without WebGL). It pours in
  once (spring `560ms cubic-bezier(.3,1.75,.45,1)`, droplet shape settles over 680 ms), swells to
  `scale 1.08` and stirs on hover or focus. Its label is a plain `Tooltip side="left"`.
- Scrolling raises the details sheet (`#library-details`): it covers the art, its top corners go
  from 24 px to square, and the art behind the window lifts and dims with it (`--cover` on
  `#app-shell`).
- A "Details" hint with a nudging chevron shows when the pointer nears the bottom.
- The Overview's Mods group and the Details rows Source, Installed from and Repository show only
  in Developer mode (`?devmode=1` in the mock); players get ROME VI's own builds.
- Graphics › Game settings (`src/features/game-settings/runtime-game-settings.tsx`) opens with a
  **Configure for my PC** row: Review (ghost) lists each change as a row, "now → recommended"
  in `text-secondary text-fg-2 tabular-nums` with the reason as its hint, then the console and a
  "Good to know" list; Apply is the default button. Options the settings file documents use its
  own line as the hint; ones no group names go under Other. Mock: `?profile=larp&larp=vodka`.
  A build whose package says its runtime applies changes live stays editable while the game
  runs: one plain line at the top ("The game is running: changes apply at once unless a row
  says otherwise"), and under a start-only row whose value is not the one the game runs with,
  "Applies the next time the game starts" as a plain line in the hint (no badge, no colour).
  The performance overlay is a `Segmented` Off / Simple / Advanced. Mock: add `&playing=1`.
- A ROME VI build's Graphics tab is called **Game settings** and is that page itself (no Back),
  in sub-sections: Display, Upscaling, Quality, Effects, Keyboard, Controller, Shaders and
  Advanced. They sit in one row under the project tabs in `text-secondary font-medium` (`gap-x-4`; short names so they fit one row),
  brightness alone telling the current one (no pills, no underline); a sub-section the build has
  nothing for is left out. Display opens with Configure for my PC, then one untitled group and
  "Performance overlay"; Keyboard is Mouse, Keyboard, then the key groups; Advanced
  ends with the settings file's unnamed options under Other and, in Developer mode, the launch
  profile's rows, then the untested options behind their Show row. Controller is Sticks,
  DualSense, Light and sound and Touchpad; the rare options (each trigger by itself, swipes, the
  DualSense Edge) and what each button does (a small `Segmented` picks on foot, driving, boat,
  flying or drone) each fold behind a Show row. Options the launcher names itself
  (`option-names.ts`) use its own line as the hint. Some rows stay away while they would do
  nothing (`option-rules.ts`): the HDR picture without HDR, swipes while the touchpad takes none,
  a launch option a newer one replaced, and what needs an NVIDIA card on a PC without one; one
  that was changed stays and says why. Each row is a
  settings.ini option, a launch option or one of the build's own (console, skip intro), in that
  file's own order of importance; one the build lacks is left out, not disabled. The sub-section
  shown is kept per build while the window is open. Mock: `?profile=larp&larp=vodka&select=romevi://release`;
  `larp=vodka-old` is a build from before the controller's options.
  The launch options (the package's `options.ini`, read when the game starts). Lists open on
  "Default (value)" where the default is known; numbers are a narrow `Input` whose placeholder is
  the default, saved on blur or Enter, empty for Default, with the unit after it in `text-fg-3`; an option that takes a word or a number (texture mip bias) is a list whose last entry, Number, puts the field before it. Only the options the package lists
  show; an older package shows the console and intro rows only. While the game runs these stay
  editable, and a changed one says "Applies the next time the game starts" in its hint.
  Controls (a ROME VI build's `bindings.ini`): Mouse (two sliders over the game's own steps with
  the value at the right in tabular figures, three switches), Keyboard (lists and switches), then
  the keys in groups (Actions, Vehicles, Aircraft, Movement, Combat, Menus and D-pad; the
  minigame keys behind a "Show" row like the untested options). A key is a rectangular chip
  (`h-7`, `rounded-md`, 1px line, no fill); clicking one shows "Press a key…" with the accent
  border and takes the next key, mouse button or wheel turn (Delete removes, Esc cancels); a `+`
  chip adds one; a ghost reset icon shows on a row not at its default. "Reset controls to
  defaults" asks for a second click (danger tint) before it resets. Locked while a game that
  does not take changes runs.
  Shaders (only for a package that prepares its shaders ahead, its `features.json`): a plain
  `text-body text-fg-2` line on what preparing does, then a Group: "Prepare shaders now" with a
  small secondary Prepare button (disabled, its hint saying why, while the game or another job
  runs), "Prepare before each Play" and "Also build the pipelines" (switches, saved per build).
  Ray Reconstruction, where its runtime's files are missing (every runtime comes with the build),
  adds a line under its hint saying that Fix and verify installs it again (mock `&runtimes=missing`).
  Preparing is a job like a warm-up: its stage and `PROGRESS done/total` count show in the
  job bar, and Stop stops it.

![Builds, Windows](design/screens/builds-windows.png)
![Builds, macOS](design/screens/builds-macos.png)
![Game settings, Display](design/screens/builds-game-settings-windows.png)
![Game settings, Keyboard](design/screens/builds-game-settings-controls-windows.png)
![Game settings, keys](design/screens/builds-game-settings-keys-windows.png)
![Game settings, Controller](design/screens/builds-game-settings-controller-windows.png)
![Game settings, what the buttons do](design/screens/builds-game-settings-buttons-windows.png)
![Game settings, Controller of an older build](design/screens/builds-game-settings-older-windows.png)
![Game settings, Shaders](design/screens/builds-game-settings-shaders-windows.png)
![Game settings, Advanced](design/screens/builds-game-settings-advanced-windows.png)
![Game settings while the game runs](design/screens/builds-game-settings-playing-windows.png)

Folded rail (left 400 px of the window):

![Rail, Windows](design/screens/builds-rail-windows.png) ![Rail, macOS](design/screens/builds-rail-macos.png)

Launcher update limited by GitHub (`?update=limited`): the card at the foot of the sidebar
(`src/features/shared/launcher-update.tsx`):

![Update limited](design/screens/builds-update-limited-windows.png)

### What's new card

`src/features/project/update-notes.tsx`, on the Overview tab when a build has an update. A card,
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

Above the cards, **All your sessions** (`MySessions`, from `bench_mine`: every session kept on the
PC in `<workspace>/bench/sessions.jsonl`) is one `rounded-lg border border-line bg-fill-1` card:
title and "N sessions · time played · since" in `text-caption text-fg-3`, then figures in a
`grid-cols-2 sm:grid-cols-3` list (label `text-caption text-fg-3`, value `text-body font-medium`).

![Session report](design/screens/builds-session-report-windows.png)

### Mods

A preset manager (`src/features/mods/mods-view.tsx`, `vicemods.tsx`). Vice Mods VI installs,
orders and runs the mods; ROME VI only chooses which of the app's presets (its profiles) each
installed build plays with, None meaning the launcher's own clean Play. No catalog, no mod cards
(`src-tauri/src/mods/vice_mods.rs`, `vicemods_bridge.rs`, `vicemods_status.rs`; mock
`src/dev/mock/vicemods.ts`, `?vicemods=missing|signedout|notlinked|ready|unknown|downloading|failed`,
`&builds=none` for no installed builds, `&offline=1` for their drive unplugged).

- Header: title and one line, then on the right *Open Vice Mods VI* (secondary) once the app is
  installed. It is never the primary button: that belongs to the setup panel's next step.
- **Setup panel**, until presets can be chosen (the app missing, signed out, an older app whose
  status file lists no `profile` in `supports`, no installed build, or no build set up in the app;
  never judged by version number). One quiet
  card (`rounded-lg border-line bg-fill-1 px-10 pt-9 pb-6`): line art of three linked tiles, a
  build, a preset (stacked layers) and Play, stroke only in `fg-4`/`fg-3` with the tile of the
  step at hand in `fg-2`; the title "Play your builds with mods" (`text-lead` semibold) and one
  sentence (`text-fg-3`); then a numbered list, flat rows between `divide-line` lines, one line
  each. The steps come from the state: Vice Mods VI installed (with its version, or *Get Vice Mods
  VI*), signed in (only when the status file says), "Choosing presets here needs a newer Vice
  Mods VI" for an older app, with "Until it's out, pick your mods in Vice Mods VI." under it
  (*Open Vice Mods VI*; no version is named, as the release with presets isn't out yet),
  a build installed (*Go to Builds*; "Connect D: to see your installed builds" with no button when
  the install folder's drive is unplugged), set up in Vice Mods VI (*Set up in Vice Mods VI*,
  `vicemods://games/detect`), and a preset picked. Done steps have a check and `text-fg-3`, later
  ones `text-fg-4`; only the next step has its button, the page's one primary button. No badges.
- Empty sections are hidden: with no installed build the tab is the header and the panel. Under
  the panel the builds list shows (flat rows, without controls) once the app is installed and
  signed in, or is older.
- **Preset page** (`mods-presets.tsx`), once presets can be chosen: profile first, after Minecraft
  Launcher's installations and Cities: Skylines II's playsets, kept flat. The page column; two panes, `grid-cols-[248px_minmax(0,1fr)] gap-12`.
  - Left, sticky: the sidebar's all-caps label "Presets" with a ghost `+` (*New preset*, asks for a
    name and the game folder when there are several). One 52 px row per preset of the builds'
    game folders: name (`text-body`, `fg` selected / `fg-2`), "5 mods" (12 px `fg-3`), a
    `AlertTriangle` when a build on it has a problem, and the faces of the builds playing it on the
    right (20 px avatars overlapping by 8 px with a `ring-page` edge, at most three, then "+n").
    Selection is `bg-fill-2` (`rounded-lg`), hover `bg-fill-1`. Under a `border-line` rule, "No
    mods · Plays clean" holds every build without a preset.
  - Right, the selected preset: its name (`font-display` 28/36 semibold), "5 mods · Used by
    Belobug", *Edit in Vice Mods VI* (secondary, `ArrowUpRight`). **Plays on**: one 68 px row per
    build, 40 px avatar, name in `text-lead`, its runtime under it (or what's in the way), and on the
    right *Play* (primary, no glow; secondary on No mods), a ghost `FolderOpen` (*Open mods folder*
    or *Open game folder*), and a ghost `X` (*Play {build} without mods*). On No mods a build that
    can play a preset has the preset `Select` before Play. Under the list one quiet line: files
    added to these folders by hand load with every preset and Vice Mods VI never deletes them;
    then "Use on another build", a dashed `Select` of the other builds of that game folder.
    **Mods**: label with "5 of 6 on" on the right, one 52 px row per mod: name (`fg`, `fg-3` when
    off), version and "Not for {runtime}" (12 px `fg-4`), On or Off as text. Read only.
- **Problems in Vice Mods VI**, said like a build's own (`vicemods_bridge.rs` `Problem`, most
  blocking first): the game folder the app has for the build is gone (*Set up in Vice Mods VI*),
  its install has no mod loader (*Set up in Vice Mods VI*), the app still starts the build from a
  program that is gone after a move (*Open Vice Mods VI*), or the chosen preset was deleted there
  (the build is under No mods with the warning; its preset `Select` is the way out). The mark sits
  by the build's name, the line under it is `text-fg-2`, and the sidebar row gets the same mark
  with the line as its tooltip. Preview with `?vicemods=problems` (`&problem=no_loader` or `moved`).
- *Open mods folder* opens the folder Vice Mods VI deploys into, from its status file (`folders`:
  the mod loader's module folder, else `mods`, else the game folder `root`); the action takes the
  build, never a path from the window.
- *Get Vice Mods VI* asks first in a dialog with the version, size and SHA-256 check. Off Windows
  the tab is one centred line (`text-body text-fg-2`) saying the app runs on Windows only, with no
  panel and no button.
- Elsewhere: the sidebar row's subtitle reads "Mods: Driving · 5" for a build with a preset, and the
  build's Overview has a **Mods** group with the same dropdown (or the one step while the app
  isn't ready). Play with a preset while signed out opens a sign-in dialog instead of starting.

![Mods, ready](design/screens/mods-ready-windows.png)
![Mods, No mods selected](design/screens/mods-clean-windows.png)
![Mods, problems in Vice Mods VI](design/screens/mods-problems-windows.png)
![Mods, new preset](design/screens/mods-new-preset-windows.png)
![Mods, Vice Mods VI missing](design/screens/mods-missing-windows.png)
![Mods, signed out](design/screens/mods-signedout-windows.png)
![Mods, builds not set up](design/screens/mods-notlinked-windows.png)
![Mods, an older Vice Mods VI](design/screens/mods-unknown-windows.png)
![Mods, an older Vice Mods VI and no installed build](design/screens/mods-nobuilds-windows.png)
![Mods, the builds' drive unplugged](design/screens/mods-offline-windows.png)
![Mods, Vice Mods VI missing and no installed build](design/screens/mods-missing-nobuilds-windows.png)
![Mods, macOS](design/screens/mods-macos.png)
![Overview, Mods row](design/screens/builds-mods-row-windows.png)
![Play with a preset, signed out](design/screens/builds-mods-signin-windows.png)

### Servers

`src/features/servers/servers-view.tsx`: the ROME VI portal's public list
(`src-tauri/src/online/servers.rs`, `GET /api/v1/public/servers`), laid out as the portal's own
server list (romevi-portal `web/src/pages/browse.tsx`), busiest first as the portal sends it; mock
`?servers=none` (empty) or `?servers=down` (unreachable). The whole list is read when the page
opens and every 15 s while it shows; search and tags filter it here.

- The page column (`PAGE_COLUMN`). Header: "Server list" and its line on the left; on the right
  two stats, "Servers" and "Players" (`text-caption text-fg-3` over 20/28 semibold).
- A search field (search icon at the left; matches name, owner, description and country) with
  *Direct connect* beside it (together 360 to 560 px), then up to 12 tag chips, below them where
  the page is narrow, the commonest first (`h-7 rounded-md border text-caption`;
  the chosen one `bg-fill-4 text-fg`).
- *Direct connect* (`direct-connect.tsx`; secondary button, `Link2` icon) stands beside the search,
  the same in the window and in Home. Its dialog has one mono field with *Join* (*Switch* while
  the game plays on a server), one line under it (what it takes, what it does, or in `warn` why it
  failed) and the addresses joined before, name and mono address, each with an ×. The field takes
  `localhost`, an IP address or a name, with a port or without one, and a server's link. A server
  the portal does not vouch for is asked about first (`TrustDialog`): what can't be checked, the
  server, its fingerprint (after a change the one before too), with *Cancel* as the primary button
  and *Join anyway* as the ghost. Mock: type `new`, `other` or `off`.
- The list is one card (`rounded-lg border border-line bg-fill-1`), rows `px-5 py-3.5` between
  hairlines: the server's icon (40 px, its initial when it has none), the name with its country's
  flag (country-flag-icons, the name in the tooltip), "by owner · game mode" and up to three
  outlined tags; then the players (`7 / 8` with a 4 px bar, `warn` from 90 %), the address in a
  mono pill with a copy button, and *Join* (primary `sm`, *Full* and disabled when full). The row
  answers to the list's width (container queries): tags, players and address drop out in that
  order as it narrows. The whole row opens the server's page.
- Empty, no match and unreachable: the centred quiet state (`Globe` icon, title, one line; *Try
  again* when unreachable). The server's version is never shown.
- *On this PC* (`LocalEntry`; `src/features/servers/local-server.ts`, `src-tauri/src/online/local.rs`):
  a ROME VI server running on this PC, which the portal may not list (no open ports). The
  launcher asks `127.0.0.1:46060` for its public facts (`PUBLIC 1` over QUIC, 500 ms timeout, off the
  window's thread) when the window opens and every 3 s while Servers shows. When one answers,
  above the search field: "ON THIS PC" in the group-label style (`mb-2`), then a card like the
  list's (`mb-8`) with one row in the list's row layout: icon (its initial), the name, "Running on
  this PC · mode", players over capacity with the bar, `127.0.0.1:46060` in the mono pill, and
  *Join* (`join_local`). Search and tags don't filter it; it goes when the server stops answering.
  Mock: `?local=1`.
  - With its portal page: a server that holds its license lease names its portal id in that
    answer (`id`), and when the portal lists it the launcher reads its page
    (`/api/v1/public/servers/{id}/page`, on a thread of its own, kept 5 minutes; a miss 1
    minute). Then the row is a listed row: the logo, the portal's name with its country's flag,
    "Running on this PC · mode" and up to three tags, and the whole row opens the
    server's page. The players, slots and address stay the server's own (`127.0.0.1:46060`),
    never the portal's. The same server's row leaves the list below (it shows once, here, where
    Join reaches it; so does a server under *On this network*, which shows its logo and opens its
    page the same way); the header's numbers still count it. On its page the status reads "Running
    on this PC" with the live dot, Players are this PC's server's, and *Join* is `join_local`;
    the rest (banner, About, Details, peak, upvotes, links) is the portal's. Mock: `?local=page`.
  - Without one (no portal id, not listed, the portal unreachable, or a page that contradicts
    the server: the portal reaching that id on another port): the bare row, with the server's
    initial; it opens nothing. No error is shown.

A server's page (`server-page.tsx`, the portal's `server-page.tsx`): *Server list* back link; the
banner at 5:1 (`max-h-[300px] rounded-xl`, an accent-soft wash when there is none); the icon
(80-96 px, `ring-4 ring-page`) over the banner's foot beside the name (`text-title`), with
Online/Offline (a dot), owner, country and tags under it. Then About and Details cards, and a side
column of two cards: *Join* (primary `lg`, full width) over *Copy link* and *Open in browser*,
then Players (with its bar), 24-hour peak, Upvotes, Region and how long it has been online. Below
768 px of page the two columns stack, the side column first.

![Servers](design/screens/servers-windows.png)
![Servers, none online](design/screens/servers-empty-windows.png)
![Direct connect](design/screens/servers-direct-windows.png)
![Direct connect, a server nobody vouches for](design/screens/servers-direct-unknown-windows.png)
![Servers, a server on this PC](design/screens/servers-local-windows.png)
![Servers, a server on this PC with its portal page](design/screens/servers-local-page-windows.png)
![The page of the server on this PC](design/screens/servers-local-page-open-windows.png)
![A server's page](design/screens/servers-page-windows.png)

**The question before a join** (`src/features/servers/permissions-prompt.tsx`, `permission-row.tsx`,
`server-words.tsx`; `src-tauri/src/online/join_prompt.rs`): a join (a start, a switch, a restart into a
server) that finds something to ask waits at the job stage "Waiting for your answer" and shows this one
dialog: the files to download, and everything the server asks to be allowed. While the player plays,
nothing is asked. What has an answer is not asked again, and with nothing to ask there is no dialog.

- The standard dialog, 680 px wide: eyebrow "Before you join", "**Server** asks for the following" with the
  name as the launcher knows it (the portal's listing, or the address of a server that has none), and
  one line: what is set to *Allow* is allowed by joining, joining works without any of it, and where every answer
  can change.
- One row for each thing, `divide-line` between them, the most sensitive first after the files: microphone,
  picture and sound, screenshots, email address, about text, files while playing, sites on the web. A row is its
  name (`text-body font-semibold`), what it means in our own words (`text-secondary text-fg-2`), what to know
  before a yes (`text-warn`), the server's words, and a `Segmented` as wide as the row: *Don't allow*, *Only this
  time*, *Allow for this server*. Profile fields have no *Only this time*: what a server got cannot be taken back.
- The server's words stand in a quote (`border-s-2 border-line`) under "The server says": the resource, then its
  reason, as plain text, never a link, at most four and "and n more resources".
- Rows start on *Allow for this server* and the files on *Always download for this server*; only the email address
  starts on *Don't allow*, as a server that got it keeps it. Nothing counts before the button is pressed, and it says
  what it does: *Allow and join* while anything is allowed, else *Join*. The sites share one choice, and opened each
  has its own.
- **A restart of the game** is said in one line and on the button (*Allow, restart and join*, *Restart and join*) only
  while the game, as it is now, has to restart. The open dialog follows the game, and the button takes no press for a
  second after it changed. So does the question that ends the story (`other-mods.tsx`). A restart that becomes
  necessary after a plain *Join* is asked about.
- **The server's mods** come first and are one thing, allowed all together or not at all (`mods-block.tsx`):
  programs in a `border-warn` box under one plain warning, then the files; each with its name, what is new about
  it, creator, source, version, size and license, *Its page* and *Report this mod*. The files row is not shown
  beside them. The button is *Allow all and join*, in focus; with a program *Allow all and join (Risky)* (danger),
  and *Cancel* is in focus. Cancel says "This server needs its mods."
- A server whose mods come from Vice Mods VI, with no token of the player's kept: a step of its own after the
  yes (`vice-mods-token.tsx`): why, how to make the token, one field that hides what is typed, *Open Vice Mods
  VI* and *Check and save*. Over the game there is no field: it says to go to the launcher's window. Settings ›
  General › Privacy has the same form, and *Remove*.
- A game that ended right after it loaded a program asks "The game closed right after … was loaded. Try again?",
  *Cancel* in focus.
- Footer: *Join* (primary; it takes no press in the first second) and *Cancel* (ghost, at the start), which ends
  the join and keeps nothing, as closing does. No time limit; Stop on the job cancels too.
- Up and down go from row to row, left and right along a choice, Ctrl+Enter joins; Enter on a choice never does.
- The window comes to the front, above every other window, and flashes in the taskbar until it is
  answered. A join from Home shows it in Home, over the game, and leaves the window where it is.
- Mock: `?permissionsPrompt=1` (one wish), `files`, `many`, `unconfirmed`, `mods`, `programs`, `crashed`, `token`.

![Before a join, one wish](design/screens/servers-permissions-one-windows.png)
![Before a join, everything at once](design/screens/servers-permissions-many-windows.png)

### Friends and messages

Friends, messages and support are the portal's own components (`@romevi/social`, from
romevi-portal `web/packages/social` at the commit `package.json` pins), not a copy: a change to
their look is made there and arrives by moving the pin. The launcher brings what differs
(`src/features/social/host.tsx`): the calls (`src/api/social.ts`, answered by
`src-tauri/src/online/social.rs`), the words (`social` in the language packs) and where names lead
(a server's page here, a profile's page on the portal in the browser). `src/styles.css` holds the
tokens and utilities the package names in its `styles.json`. New messages arrive on the package's
own connection to Stream, at once.

- Wide windows (`xl`): the portal's rail on the right of `<main>`, `w-[clamp(248px,20vw,288px)]`,
  frosted like the sidebar (`bg-page/55 backdrop-blur-lg`). A conversation opens in its place, from
  a friend's message button or a group's row; Back returns to the list. Narrower windows: the
  portal's button after the nav opens the same list as a sheet, with an accent dot while requests
  or messages wait. There is no other place for messages.
- A friend on a listed server has a Join button, which starts the game there.
- Signed out: an icon, "See where your friends play", one line and *Sign in* (primary `sm`)
  (`signed-out.tsx`).
- Mock (`src/dev/mock/social.ts`): `?friends=none` or `down`, `?chat=off`; writing to Ana, she
  answers.

![Friends](design/screens/friends-windows.png)
![Friends signed out](design/screens/friends-signedout-windows.png)
![Friends in a narrower window](design/screens/friends-sheet-windows.png)
![A conversation](design/screens/friends-conversation-windows.png)
![A group's settings](design/screens/friends-group-windows.png)

### Support

`src/features/social/support-view.tsx`: a page of its own in the nav. The page column and header of
every page around the portal's list of the player's tickets, its *New ticket* form, and a ticket
with its answers, the reply box and *Close ticket*.

![Support](design/screens/support-windows.png)
![A ticket](design/screens/support-ticket-windows.png)

### The overlay in the game

`src/social/`, a second page of the launcher (`social.html`), drawn over the running game by the
game's own program and answered by the launcher (`src-tauri/src/window/social/`). It is the same
app: the friends list, Servers, the settings and the build's pages are the window's own
components, in another frame. What it may ask of the launcher is the table in
`src-tauri/src/api/social.rs`: nothing about installing, changing or removing builds, no folders. To
players it is ROME VI: no text, commit note or picture calls it by our old working title, another company's mark.

- Home opens it (Settings › Shaders and launch › Key for ROME VI in the game; both of a controller's sticks held
  pressed too). The game slides it down and up; the page itself does not move.
- Two shapes, the last one used kept by the launcher (`overlay.compact`): full screen, and *Compact*, a
  panel that hangs from the middle of the top edge, at most 880 × 640 and 78 % of the screen each way,
  with the game clear around it and neither dimmed nor blurred. Its bottom corners are 16 px round, with
  a line in `border-line` along its sides and bottom. Both slide from the top, and one grows or shrinks
  into the other; the game's program gives the size (`src/social/compact.ts`).
- A bar like the window's (`h-16 bg-page`): the mark, the tabs SERVERS · GAME · SETTINGS in the top nav's
  type, the account's picture (its settings), the button to the other shape (its tooltip names it) and
  the close button. It opens on Servers, then on the tab last used. Support is the window's and the
  portal's, not the overlay's.
- The portal's friends list down the edge (`w-[clamp(280px,20vw,320px)]`), beside every page in either
  shape: requests, groups, adding, search, blocked people, and a conversation in its place.
- Compact: the pages' sides are 24 px instead of 48, and Settings has its sections in a row on top.
- Servers: Join is Switch while the game is on a server. During a switch every Join is off, a friend's
  too; the overlay closes itself when the game's cover goes up, and stays if it is opened again under
  it. A refused switch says why, open or closed. The page of the server played on has *Leave the
  server*: one press, no question, back to single player; the button reads how far that got.
- Game: the build that plays, to read: this session's time and frame rate as they move, the last one's,
  its log, what changed, the player's notes; *Quit game*, asked about once more, and on a server *Leave
  the server* before it, as one on this PC or the home network may have no page.
- Settings: ROME VI's own: General (language, the key, privacy), Voice, Account. The game's settings are
  its launcher's, and are not in it.
- Someone's profile opens over the tab's page, as the portal shows it. Nothing opens a browser over
  the game but signing in; a web link is copied, and a notice says so.
- Escape goes back one step (a dialog, a profile, a conversation, a server's page), then
  closes it. Closed, only notices show: a new message (top right).
- Signed out, the friends list asks for the sign-in and says that ROME VI never asks for a password,
  a code or a payment in the game.
- Its engine is not a browser: no `:has()`, container units, subgrid, `mask-image` or
  `Element.animate` in what is only its own; `overlay.css` and `icon-colour.ts` hold what it needs
  otherwise. Check a change to it in the engine too, not in a browser alone.
- Its first picture waits for nothing it does not show. `social.html` draws the overlay's shape by itself
  (the bar, five rows of Servers, the friends list) before the app's files are there; the game draws the
  same bar and friends list before the page runs, so a change to these places is one in romevi-server
  too. The first files are the bar, Servers and the shape of the friends list; the other pages, the
  dialogs and the faces for other scripts are files of their own, loaded when they are needed or once
  the overlay stands (`src/social/warm.ts`). `public/social-ahead.js` asks the launcher for the first
  picture's data while the app is still read. `src/social/first-files.test.mjs` holds the sizes.
  Nothing in it pulses or spins: the engine draws the whole page again for every step.
- In a browser: `/social.html` over a picture of the game, with the mock, in a frame of the size it has in
  the game; Home opens and closes it, `?compact=1` starts with the panel.

![The overlay on Servers](design/screens/social-servers-windows.png)
![The overlay as a panel](design/screens/social-compact-windows.png)
![The panel with a conversation](design/screens/social-compact-chat-windows.png)
![The overlay on Game](design/screens/social-game-windows.png)
![The overlay on Settings](design/screens/social-settings-windows.png)

### Add a build › On this PC

`src/features/add-build/found-builds.tsx`, the third tab of Add a build. Before a folder is chosen
it says what happens (looked through two folders deep, used in place, nothing copied); the footer's
one primary button is *Choose folder…*. The matches are flat rows between hairlines, no cards: a
checkbox, the project's name, the folder in small `text-fg-3` (left to right in every language),
then one line saying what it is and, for a name match, that it is a guess. Remote matches start
ticked, guesses don't; a row that can't be added (installed already, the same project found again)
is dimmed with its reason and no checkbox to tick. A pick that fails says why under its row and
stays ticked. Logic in `src-tauri/src/projects/find_builds.rs` (matching) and `app/find_actions.rs`
(adopting).

![Add a build, builds found on this PC](design/screens/builds-found-on-pc-windows.png)

### Settings

`src/features/settings/settings-view.tsx` draws one section at a time as flat rows; the sidebar
chooses which (see above). Section title in `font-display text-section`, groups `space-y-10`.
Changing section scrolls the pane to the top. General › Privacy has "Share play sessions" (on by
default: each session of a channel build goes to the portal's benchmark when it ends,
`play/record.rs` `keep_and_share`; no question after a session), then "Send gameplay telemetry" (on
by default; off, the game records and sends no telemetry on any server and joining is never
blocked; it needs the server's owner too; applies at once, even in play,
`src-tauri/src/online/join.rs`), and ends with "Show what I'm playing on Discord" (on by
default, `src-tauri/src/integrations/discord.rs`) and "Show the server on Discord and let friends
join" (on by default, greyed out while the first is off: the server's name, logo and party size,
and the Join button). Privacy ends with "What servers may do" (`src/features/settings/server-permissions.tsx`,
`src-tauri/src/online/permissions.rs`), in Home too: the recordings that run now, each with *End*
(`danger`), as nothing in the game shows them; then a block for each server with an answer: every
permission with a `Switch`, or "This visit" and *Take back* for *Only this time*; when it last took a
screenshot; what came of files on this visit; the profile fields as the portal has them; and *Forget this
server*. A change counts at once, also while the player is there. Storage's "Server assets" group offers *Ask* (the default), *Always* and
*Never* as one segmented row, then the cache's size. Shaders and launch, on Windows, has "Strict handle checks
for server pages" after the quit keys (on by default; off, the game starts with
`ROMEVI_PAGES_STRICT_HANDLES=0` and the sandbox that draws server pages lets a closed handle's use
fail instead of ending, for graphics drivers that crash it; `play/channel.rs` `play_channel`). Its two-up rows ("Warm up shaders before playing", "Also build the GPU pipelines") show in Developer only and say they act on VIctory builds; a ROME VI build prepares its shaders in its Game › Shaders. About: the team's line (ROME VI's own code is
source-available), "This launcher" (it began as a VILauncher fork, heavily changed; those parts
stay GPL), "Licenses" (Read opens `licenses-dialog.tsx`: what the launcher is licensed under,
where this version's source is, and folded texts: NOTICE.md, the built-in
THIRD-PARTY-LICENSES.txt, the GPL, the additional terms and the ROME VI license; a footer button
opens the portal's Licenses page), and the legal notice.

![Settings, General](design/screens/settings-general-windows.png)
![What servers may do](design/screens/settings-permissions-windows.png)
![Settings, General, macOS](design/screens/settings-general-macos.png)
![Settings, Appearance](design/screens/settings-appearance-windows.png)
![Settings, Graphics](design/screens/settings-graphics-windows.png)

### Update screen

`src/features/updater/update-screen.tsx` (logic in `screen.ts`), in its own borderless
460 x 280 window (`src-tauri/src/window/update_screen.rs`); mock: `?view=updater&update=available`
or `&update=fail`.

- `bg-ground` with the Vice City pattern (`public/patterns/vice.svg`, eight 24 px line icons on
  a 240 px tile) at `opacity-[0.075]`, masked clear in the middle
  (`radial-gradient(ellipse_at_center,transparent_22%,...)`), drifting diagonally over 120 s.
- One centred group, `max-w-[340px]`: the ROME VI mark (`/logo.png`, `h-16`), the wordmark
  ("ROME VI" 21 px, Launcher 26 px script), one status line `text-[13px] leading-[18px] font-medium text-white/78`,
  then a `h-[3px]` bar (`max-w-[280px]`, track `bg-white/10`, fill `#e0338a`) with percent and
  bytes in `text-[11px] text-white/42` under it. The numbers keep their row so nothing jumps.
- The update is required: no close button and no Not now. On failure: the reason (two lines at
  most), Try again (primary `sm`) and the website's Downloads page (ghost `sm`).
- Downloaded: 900 ms on the full bar, then restart. No other copy, no changelog here.

![Update screen, downloading](design/screens/updater-downloading-windows.png)
![Update screen, failed](design/screens/updater-failed-windows.png)

### Game splash

`src-tauri/src/window/splash.rs`, Windows only, not in the browser mock (no screenshot). The game's own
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
| `mods-*` | `/?vicemods=ready` (or `missing`, `signedout`, `notlinked`, `unknown`); `mods-nobuilds`: `unknown&builds=none`, `mods-offline`: that `&offline=1`, `mods-missing-nobuilds`: `missing&builds=none` | MODS; `mods-preset`: a build's ›; `mods-new-preset`: New preset |
| `builds-mods-*` | `/?vicemods=ready&select=Belobug/VIctory-Belobug-AMD` (`signedout` for `-signin`) | Overview's Mods row; `-signin`: Play |
| `servers`, `servers-empty`, `servers-local`, `servers-local-page` | `/` (`/?servers=none`, `/?local=1`, `/?local=page`) | SERVERS |
| `servers-direct`, `servers-direct-unknown` | `/` | SERVERS, Direct connect; `-unknown`: join `new.example.com` |
| `servers-local-page-open` | `/?local=page` | SERVERS, then the On this PC row |
| `servers-page` | `/` | SERVERS, then Vice Roleplay |
| `servers-permissions-one` | `/?permissionsPrompt=1` | SERVERS |
| `servers-permissions-many` | `/?permissionsPrompt=many` | SERVERS |
| `settings-permissions` | `/?recording=1` | SETTINGS |
| `friends`, `support` | `/` at 1440 x 900 (`support`: 1280 x 800) | SUPPORT |
| `friends-signedout` | `/?account=signed-out` | SERVERS |
| `friends-sheet` | `/` at 1100 x 760 | SERVERS, then the friends button |
| `friends-conversation`, `friends-group` | `/` | SERVERS, Ana's message button; Dock racers, then its settings |
| `support-ticket` | `/` | SUPPORT, then the first ticket |
| `social-*` | `/social.html?playing=1&profile=larp&larp=vodka&select=romevi://release` at 1600 x 900 | the tab; `social-friends`: Ana's message button |
| `settings-*` | `/` | SETTINGS, then the section |
| `updater-*` | `/?view=updater&update=available` (or `fail`) | window 460 x 280 |
